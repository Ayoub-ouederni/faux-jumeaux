//! The core: runs decoded instructions.
//!
//! # Why the loop looks unusual
//!
//! The obvious interpreter, `loop { match op { ... } }`, is twenty times too expensive in a Soroban
//! contract. The network charges a WebAssembly `block` in advance, *with everything it contains*,
//! even the arms of the `match` that are not taken: 47 instructions are paid for each one executed.
//! Only `loop`, `if`, `else` and functions are charged when entered (see `visit_block` in the
//! `translator.rs` of soroban-wasmi).
//!
//! So here every arm is its own small `loop`, which keeps going while the next instruction is of the
//! same kind, and the less common instructions live in a second loop that is only paid for when
//! entered. The measured price went from about 6,900 network instructions per step to about 280.
//!
//! # Soundness
//!
//! The core works on raw pointers, with these invariants:
//! - `Memory` has a size fixed at compile time and every data address is checked against it;
//! - cells only come from `decode`, so register offsets are at most `32 * 4`, inside the 33 slots;
//! - `pc` always points into the code or to the `ILLEGAL` cell that closes it: every jump is checked,
//!   and running off the end of the code stops at that cell;
//! - stores below `code_len` are refused, so a decoded cell can never go stale.

use crate::decode::{decode, op, Cell};
use crate::slice::{CALL_STEPS, SLICE_PAGES, SLICE_STEPS};
use crate::{call, Image, Memory, Stop, MAX_OUTPUT, MAX_TRANSFER, PAGE_SHIFT, RAM_SIZE};

/// 32 registers, and a slot for writes to `x0`.
const REGISTER_SLOTS: usize = 33;
const SP: usize = 2;
const A0: usize = 10;
const A1: usize = 11;
const A7: usize = 17;
/// Highest address the program can read or write.
const LAST: u32 = RAM_SIZE as u32 - 4;

/// What must be kept, besides memory pages, to resume a run later.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct State {
    pub registers: [u32; 32],
    pub pc: u32,
    /// Instructions executed so far.
    pub steps: u32,
    pub input_pos: u32,
    pub output_len: u32,
}

impl State {
    /// Meaningful after [`Stop::Exit`].
    pub fn exit_code(&self) -> u32 {
        self.registers[A0]
    }
}

/// One program, running on one input.
pub struct Machine<'m> {
    memory: &'m mut Memory,
    code_len: u32,
    registers: [u32; REGISTER_SLOTS],
    pc: u32,
    steps: u32,
    streams: Streams<'m>,
}

/// How far the input has been read and the output written.
#[derive(Clone, Copy)]
struct Streams<'m> {
    input: &'m [u8],
    input_pos: usize,
    output_len: usize,
}

impl<'m> Machine<'m> {
    /// Starts a program already loaded in `memory`, which must otherwise be blank.
    pub fn start(memory: &'m mut Memory, image: &Image, input: &'m [u8]) -> Self {
        let mut registers = [0; REGISTER_SLOTS];
        registers[SP] = image.data_addr() as u32;
        memory.cells[image.code_len() / 4] = Cell::ILLEGAL;
        Machine {
            memory,
            code_len: image.code_len() as u32,
            registers,
            pc: 0,
            steps: 0,
            streams: Streams { input, input_pos: 0, output_len: 0 },
        }
    }

    /// Continues from a saved state. The memory pages must have been restored by the caller.
    ///
    /// Returns `None` if the state cannot be one of this program on this input.
    pub fn resume(
        memory: &'m mut Memory,
        image: &Image,
        input: &'m [u8],
        state: &State,
    ) -> Option<Self> {
        let valid = state.pc % 4 == 0
            && (state.pc as usize) < image.code_len()
            && state.input_pos as usize <= input.len()
            && state.output_len as usize <= MAX_OUTPUT;
        if !valid {
            return None;
        }
        let mut machine = Machine::start(memory, image, input);
        machine.registers[1..32].copy_from_slice(&state.registers[1..]);
        machine.pc = state.pc;
        machine.steps = state.steps;
        machine.streams.input_pos = state.input_pos as usize;
        machine.streams.output_len = state.output_len as usize;
        Some(machine)
    }

    pub fn state(&self) -> State {
        let mut registers = [0; 32];
        registers.copy_from_slice(&self.registers[..32]);
        State {
            registers,
            pc: self.pc,
            steps: self.steps,
            input_pos: self.streams.input_pos as u32,
            output_len: self.streams.output_len as u32,
        }
    }

    pub fn steps(&self) -> u32 {
        self.steps
    }

    /// Pages of memory written to since the memory was last blank, or since
    /// [`Memory::forget_touched`].
    pub fn pages_written(&self) -> u32 {
        self.memory.pages_touched()
    }

    pub fn output_len(&self) -> usize {
        self.streams.output_len
    }

    pub fn output(&self) -> &[u8] {
        self.memory.output(self.streams.output_len)
    }

    /// Meaningful after [`Stop::Exit`].
    pub fn exit_code(&self) -> u32 {
        self.registers[A0]
    }

    /// Runs until the program stops, or until it takes a jump after having executed more than
    /// `allowance` further instructions.
    ///
    /// Counting only at jumps keeps the count cheap. It is still exact, and it does not depend on
    /// how a run is cut: the instructions between two jumps are never split.
    pub fn run(&mut self, allowance: u32) -> Stop {
        self.run_as::<false>(allowance)
    }

    /// Runs one slice of a long run (see [`crate::slice`]): the same machine, which also pauses just
    /// before the instruction that would need one page of memory too many.
    ///
    /// Where a slice ends only depends on where it starts. Everybody cuts a run at the same places.
    pub fn run_slice(&mut self) -> Stop {
        self.memory.visited.fill(0);
        // Pages that only hold code never change: they cost nothing to show.
        self.memory.visited[..self.code_len as usize >> PAGE_SHIFT].fill(READ);
        self.run_as::<true>(SLICE_STEPS)
    }

    #[inline(never)]
    fn run_as<const SLICE: bool>(&mut self, allowance: u32) -> Stop {
        let code_len = self.code_len;
        // A store is legal between `code_len` and LAST; one unsigned comparison checks both ends.
        let store_span = LAST - code_len;
        let start_budget = allowance.min(i32::MAX as u32) as i32;
        let mut budget = start_budget;

        let mut streams = self.streams;
        let memory: *mut Memory = &mut *self.memory;
        let registers: *mut [u32; REGISTER_SLOTS] = &mut self.registers;

        // SAFETY: see the module documentation. `memory` and `registers` are the only way these two
        // are reached until the loop is over.
        unsafe {
            let ram = (&raw mut (*memory).ram).cast::<u8>();
            let cells = (&raw mut (*memory).cells).cast::<u8>();
            let touched = (&raw mut (*memory).touched).cast::<u8>();
            let visited = (&raw mut (*memory).visited).cast::<u8>();
            let regs = registers.cast::<u8>();

            // The current cell, the first cell since the last jump, and the current operation.
            let mut at = cells.add(self.pc as usize * 2);
            let mut since = at;
            let mut o;
            // Why an `ecall` stopped the program, if one did.
            let mut requested = None;
            // Only for a slice: the pages it visits, and what it paid for calls on top of their step.
            let mut visits = Visits { code_len, left: SLICE_PAGES as u32, refused: false };
            let mut surcharge = 0i32;

            macro_rules! field { ($n:literal) => { *at.add($n) as usize } }
            macro_rules! imm { () => { *at.add(4).cast::<i32>() } }
            macro_rules! a { () => { *regs.add(field!(2)).cast::<u32>() } }
            macro_rules! b { () => { *regs.add(field!(3)).cast::<u32>() } }
            macro_rules! set { ($v:expr) => {{ let v: u32 = $v; *regs.add(field!(1)).cast::<u32>() = v; }} }
            macro_rules! pc { () => { (at as usize).wrapping_sub(cells as usize) as u32 / 2 } }
            macro_rules! executed { () => { ((at as usize).wrapping_sub(since as usize) >> 3) as i32 } }
            macro_rules! address { () => { a!().wrapping_add(imm!() as u32) } }

            'run: loop {
                // What is seldom needed, before the instruction at `at`: to decode it or, in a slice, to note
                // that it uses a page for the first time. A call from the loop below would be paid for by
                // every instruction, so that loop comes back here instead.
                loop {
                    if !SLICE {
                        *at.cast::<Cell>() = decode_at(ram, pc!());
                    } else if !visits.prepare(memory, registers, pc!()) {
                        break 'run
                    }
                    o = *at;
                    if o != op::EMPTY { break }
                }

                'fast: loop {
                    // Every macro below is one arm: a loop over consecutive instructions of one kind.
                    macro_rules! next { ($op:path) => { at = at.add(8); o = *at; if o != $op { break } } }
                    macro_rules! compute { ($op:path, $v:expr) => { loop { set!($v); next!($op); } } }
                    // An unaligned access may straddle two pages.
                    macro_rules! pages { ($ad:expr, $t:ty) => {
                        ($ad as usize >> PAGE_SHIFT, ($ad as usize + size_of::<$t>() - 1) >> PAGE_SHIFT)
                    } }
                    macro_rules! visit { ($kind:expr, $pages:expr) => {
                        let (first, last) = $pages;
                        if *visited.add(first) & *visited.add(last) & $kind == 0 { break 'fast }
                    } }
                    macro_rules! load { ($op:path, $t:ty) => { loop {
                        let ad = address!();
                        if ad > LAST { break 'run }
                        if SLICE { visit!(READ, pages!(ad, $t)); }
                        set!(ram.add(ad as usize).cast::<$t>().read_unaligned() as i32 as u32);
                        next!($op);
                    } } }
                    macro_rules! store { ($op:path, $t:ty) => { loop {
                        let ad = address!();
                        if ad.wrapping_sub(code_len) > store_span { break 'run }
                        if SLICE { visit!(WRITTEN, pages!(ad, $t)); }
                        ram.add(ad as usize).cast::<$t>().write_unaligned(b!() as $t);
                        if !SLICE {
                            let (first, last) = pages!(ad, $t);
                            *touched.add(first) = 1;
                            if size_of::<$t>() > 1 { *touched.add(last) = 1; }
                        }
                        next!($op);
                    } } }
                    // `target` has been checked. The jump is taken even when it exhausts the budget, so a
                    // paused machine is always between two instructions.
                    macro_rules! jump { ($target:expr) => {{
                        let target: u32 = $target;
                        budget = budget.wrapping_sub(executed!() + 1);
                        at = cells.add(target as usize * 2);
                        since = at;
                        if budget < 0 { break 'run }
                    }} }
                    macro_rules! branch { ($op:path, $taken:expr) => { loop {
                        if $taken {
                            let target = imm!() as u32;
                            if target >= code_len { break 'run }
                            jump!(target);
                        } else {
                            at = at.add(8);
                        }
                        o = *at;
                        if o != $op { break }
                    } } }

                    match o {
                        op::EMPTY => break 'fast,
                        op::ADDI => compute!(op::ADDI, a!().wrapping_add(imm!() as u32)),
                        op::LW => load!(op::LW, i32),
                        op::SW => store!(op::SW, u32),
                        op::ADD => compute!(op::ADD, a!().wrapping_add(b!())),
                        op::BNE => branch!(op::BNE, a!() != b!()),
                        op::BEQ => branch!(op::BEQ, a!() == b!()),
                        op::LBU => load!(op::LBU, u8),
                        op::SLLI => compute!(op::SLLI, a!().wrapping_shl(imm!() as u32)),
                        op::SRLI => compute!(op::SRLI, a!().wrapping_shr(imm!() as u32)),
                        op::ANDI => compute!(op::ANDI, a!() & imm!() as u32),
                        op::LUI => compute!(op::LUI, imm!() as u32),
                        op::BLTU => branch!(op::BLTU, a!() < b!()),
                        op::BGEU => branch!(op::BGEU, a!() >= b!()),
                        op::SB => store!(op::SB, u8),
                        op::JALR => loop {
                            let target = address!() & !1;
                            if target & 3 != 0 || target >= code_len { break 'run }
                            set!(pc!() + 4);
                            jump!(target);
                            o = *at;
                            if o != op::JALR { break }
                        },
                        // The less common instructions, in a loop of their own.
                        _ => loop {
                            match o {
                                op::BLT => branch!(op::BLT, (a!() as i32) < b!() as i32),
                                op::BGE => branch!(op::BGE, a!() as i32 >= b!() as i32),
                                op::LB => load!(op::LB, i8),
                                op::LH => load!(op::LH, i16),
                                op::LHU => load!(op::LHU, u16),
                                op::SH => store!(op::SH, u16),
                                op::SLTI => compute!(op::SLTI, ((a!() as i32) < imm!()) as u32),
                                op::SLTIU => compute!(op::SLTIU, (a!() < imm!() as u32) as u32),
                                op::XORI => compute!(op::XORI, a!() ^ imm!() as u32),
                                op::ORI => compute!(op::ORI, a!() | imm!() as u32),
                                op::SRAI => compute!(op::SRAI, (a!() as i32).wrapping_shr(imm!() as u32) as u32),
                                op::SUB => compute!(op::SUB, a!().wrapping_sub(b!())),
                                op::SLL => compute!(op::SLL, a!().wrapping_shl(b!())),
                                op::SLT => compute!(op::SLT, ((a!() as i32) < b!() as i32) as u32),
                                op::SLTU => compute!(op::SLTU, (a!() < b!()) as u32),
                                op::XOR => compute!(op::XOR, a!() ^ b!()),
                                op::SRL => compute!(op::SRL, a!().wrapping_shr(b!())),
                                op::SRA => compute!(op::SRA, (a!() as i32).wrapping_shr(b!()) as u32),
                                op::OR => compute!(op::OR, a!() | b!()),
                                op::AND => compute!(op::AND, a!() & b!()),
                                op::MUL => compute!(op::MUL, a!().wrapping_mul(b!())),
                                op::MULH => compute!(op::MULH, ((a!() as i32 as i64 * b!() as i32 as i64) >> 32) as u32),
                                op::MULHSU => compute!(op::MULHSU, ((a!() as i32 as i64 * b!() as i64) >> 32) as u32),
                                op::MULHU => compute!(op::MULHU, ((a!() as u64 * b!() as u64) >> 32) as u32),
                                op::DIV => compute!(op::DIV, divide_signed(a!(), b!())),
                                op::DIVU => compute!(op::DIVU, a!().checked_div(b!()).unwrap_or(u32::MAX)),
                                op::REM => compute!(op::REM, remainder_signed(a!(), b!())),
                                op::REMU => compute!(op::REMU, a!().checked_rem(b!()).unwrap_or(a!())),
                                op::JAL => loop {
                                    let target = imm!() as u32;
                                    if target >= code_len { break 'run }
                                    set!(pc!() + 4);
                                    jump!(target);
                                    o = *at;
                                    if o != op::JAL { break }
                                },
                                op::ECALL => loop {
                                    if SLICE {
                                        if !visits.add_call(memory, registers, &streams) { break 'run }
                                        // Never below zero: only a jump may find the budget exhausted.
                                        let paid = budget.min(CALL_STEPS);
                                        budget -= paid;
                                        surcharge += paid;
                                    }
                                    requested = system_call(memory, registers, code_len, &mut streams);
                                    if requested.is_some() { break 'run }
                                    next!(op::ECALL);
                                },
                                _ => break 'run,
                            }
                            if o < op::RARE { break }
                        },
                    }
                }
            }

            // Work out why the loop ended, once, rather than keeping track of it all along.
            let paused = budget < 0 || visits.refused;
            let finished = requested == Some(Stop::Exit);
            let used = (start_budget.wrapping_sub(budget) - surcharge + executed!() + finished as i32) as u32;
            self.steps = self.steps.saturating_add(used);
            self.pc = pc!();
            self.streams = streams;
            let stop = match *at {
                _ if paused => Stop::Paused,
                op::ECALL => requested.unwrap_or(Stop::BadInstruction),
                op::LW | op::SW | op::LBU | op::SB | op::LB | op::LH | op::LHU | op::SH => Stop::BadAccess,
                op::BNE | op::BEQ | op::BLTU | op::BGEU | op::BLT | op::BGE | op::JAL | op::JALR => Stop::BadJump,
                _ => Stop::BadInstruction,
            };
            self.blame_stack(stop)
        }
    }

    /// A bad access made while the stack pointer is outside memory, or inside the code, is a stack
    /// that overflowed.
    fn blame_stack(&self, stop: Stop) -> Stop {
        let sp = self.registers[SP];
        if stop == Stop::BadAccess && (sp < self.code_len || sp > RAM_SIZE as u32) {
            return Stop::StackFull;
        }
        stop
    }
}

/// Serves an `ecall`. Returns why the program must stop, or `None` to go on.
///
/// # Safety
/// `memory` and `registers` must be valid, and nothing else may hold a reference into them.
#[inline(never)]
unsafe fn system_call(
    memory: *mut Memory,
    registers: *mut [u32; REGISTER_SLOTS],
    code_len: u32,
    streams: &mut Streams,
) -> Option<Stop> {
    let (memory, registers) = (&mut *memory, &mut *registers);
    let (address, length) = (registers[A0] as usize, registers[A1] as usize);
    match registers[A7] {
        call::EXIT | call::EXIT_LINUX => Some(Stop::Exit),
        call::OUT_OF_MEMORY => Some(Stop::HeapFull),
        call::OUT_OF_SCOPE => Some(Stop::OutOfScope),
        call::READ => {
            let rest = &streams.input[streams.input_pos..];
            let bytes = &rest[..length.min(rest.len())];
            if address < code_len as usize || address > RAM_SIZE - bytes.len() {
                return Some(Stop::BadAccess);
            }
            if !bytes.is_empty() {
                let end = address + bytes.len();
                memory.ram[address..end].copy_from_slice(bytes);
                memory.touched[address >> PAGE_SHIFT..=(end - 1) >> PAGE_SHIFT].fill(1);
            }
            streams.input_pos += bytes.len();
            registers[A0] = bytes.len() as u32;
            None
        }
        call::WRITE => {
            if address > RAM_SIZE || length > RAM_SIZE - address {
                return Some(Stop::BadAccess);
            }
            if length > MAX_TRANSFER {
                return Some(Stop::BadAccess);
            }
            if length > MAX_OUTPUT - streams.output_len {
                return Some(Stop::OutputFull);
            }
            let end = streams.output_len + length;
            memory.output[streams.output_len..end]
                .copy_from_slice(&memory.ram[address..address + length]);
            streams.output_len = end;
            None
        }
        _ => Some(Stop::BadInstruction),
    }
}

/// What a slice has done with a page: read it, or written to it as well.
const READ: u8 = 1;
const WRITTEN: u8 = 2;

/// The pages a slice may still visit.
struct Visits {
    code_len: u32,
    left: u32,
    /// It asked for more than that.
    refused: bool,
}

impl Visits {
    /// Notes a visit to the pages `first..=last`. Returns `false`, and notes nothing, if that is more
    /// than the slice may.
    #[inline(never)]
    fn add(&mut self, memory: &mut Memory, kind: u8, first: usize, last: usize) -> bool {
        let pages = &mut memory.visited[first..=last];
        let new = pages.iter().filter(|page| **page == 0).count() as u32;
        if new > self.left {
            self.refused = true;
            return false;
        }
        self.left -= new;
        pages.iter_mut().for_each(|page| *page |= READ | kind);
        if kind == WRITTEN {
            memory.touched[first..=last].fill(1);
        }
        true
    }

    /// Decodes the instruction at `pc`, or notes the pages it accesses if it is decoded already.
    ///
    /// # Safety
    /// As for [`system_call`]. `pc` must be inside the code.
    #[inline(never)]
    unsafe fn prepare(
        &mut self,
        memory: *mut Memory,
        registers: *const [u32; REGISTER_SLOTS],
        pc: u32,
    ) -> bool {
        let cell = (&raw mut (*memory).cells).cast::<Cell>().add(pc as usize / 4);
        if (*cell).op != op::EMPTY {
            return self.add_access(memory, registers, pc);
        }
        *cell = decode_at((&raw const (*memory).ram).cast(), pc);
        true
    }

    /// The same, for the memory that the instruction at `pc`, already decoded, is about to use.
    ///
    /// # Safety
    /// As for [`system_call`].
    #[inline(never)]
    unsafe fn add_access(
        &mut self,
        memory: *mut Memory,
        registers: *const [u32; REGISTER_SLOTS],
        pc: u32,
    ) -> bool {
        let (memory, registers) = (&mut *memory, &*registers);
        let cell = memory.cells[pc as usize / 4];
        let (kind, size) = match cell.op {
            op::SW => (WRITTEN, 4),
            op::SH => (WRITTEN, 2),
            op::SB => (WRITTEN, 1),
            op::LW => (READ, 4),
            op::LH | op::LHU => (READ, 2),
            op::LB | op::LBU => (READ, 1),
            _ => return true,
        };
        let address = registers[cell.rs1 as usize / 4].wrapping_add(cell.imm as u32);
        // An access that is about to be refused.
        if address > LAST || (kind == WRITTEN && address < self.code_len) {
            return true;
        }
        let address = address as usize;
        self.add(memory, kind, address >> PAGE_SHIFT, (address + size - 1) >> PAGE_SHIFT)
    }

    /// The same, for the memory an `ecall` is about to use.
    ///
    /// # Safety
    /// As for [`system_call`].
    #[inline(never)]
    unsafe fn add_call(
        &mut self,
        memory: *mut Memory,
        registers: *const [u32; REGISTER_SLOTS],
        streams: &Streams,
    ) -> bool {
        let (memory, registers) = (&mut *memory, &*registers);
        let (address, length) = (registers[A0] as usize, registers[A1] as usize);
        let (kind, length) = match registers[A7] {
            call::READ => (WRITTEN, length.min(streams.input.len() - streams.input_pos)),
            call::WRITE => (READ, length),
            _ => return true,
        };
        // Nothing to use, or a call that is about to be refused.
        if length == 0
            || length > MAX_TRANSFER
            || address > RAM_SIZE - length
            || (kind == WRITTEN && address < self.code_len as usize)
        {
            return true;
        }
        self.add(memory, kind, address >> PAGE_SHIFT, (address + length - 1) >> PAGE_SHIFT)
    }
}

/// # Safety
/// `pc + 4` must be inside the memory at `ram`.
#[inline]
unsafe fn decode_at(ram: *const u8, pc: u32) -> Cell {
    decode(ram.add(pc as usize).cast::<u32>().read_unaligned(), pc)
}

// RISC-V never traps on a division: it defines the result of the two impossible cases.
#[inline(always)]
fn divide_signed(a: u32, b: u32) -> u32 {
    match b {
        0 => u32::MAX,
        _ => (a as i32).wrapping_div(b as i32) as u32,
    }
}

#[inline(always)]
fn remainder_signed(a: u32, b: u32) -> u32 {
    match b {
        0 => a,
        _ => (a as i32).wrapping_rem(b as i32) as u32,
    }
}
