//! The machine of the contract behind a plain WebAssembly interface: no bindings generator, only
//! numbers and buffers. `js/machine.mjs` is the other half.
//!
//! Usage: write a program at `program_buffer(side)` and call `load`; write an input at
//! `input_buffer()`; call `duel`; read the results of each side. For runs too long to be judged in one go,
//! see `trace.rs`.
#![cfg_attr(target_family = "wasm", no_std)]
#![cfg(target_family = "wasm")]

mod trace;

use faux_jumeaux_machine::{
    run_original, run_rewrite, Image, Limits, Machine, Memory, Original, HEADER_LEN, MAX_INPUT, MAX_PROGRAM,
};

/// Returned by [`duel`] when the total number of steps was not enough to decide.
const DOES_NOT_FIT: u32 = 255;

struct Side {
    file: [u8; MAX_PROGRAM],
    file_len: usize,
    image: Option<Image>,
    memory: Memory,
    steps: u32,
    pages: u32,
    exit_code: u32,
    output_len: usize,
}

impl Side {
    const EMPTY: Side = Side {
        file: [0; MAX_PROGRAM],
        file_len: 0,
        image: None,
        memory: Memory::EMPTY,
        steps: 0,
        pages: 0,
        exit_code: 0,
        output_len: 0,
    };

    /// Undoes what the previous run wrote, and gives the memory back.
    fn rewind(&mut self) -> (&mut Memory, Image) {
        let image = self.image.expect("no program loaded");
        self.memory.rewind(&image, &self.file[HEADER_LEN..self.file_len]);
        (&mut self.memory, image)
    }
}

struct Bench {
    sides: [Side; 2],
    input: [u8; MAX_INPUT],
}

static mut BENCH: Bench = Bench { sides: [Side::EMPTY; 2], input: [0; MAX_INPUT] };

/// # Safety
/// WebAssembly has one thread here, and no exported function calls another one while holding this.
unsafe fn bench() -> &'static mut Bench {
    &mut *(&raw mut BENCH)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[no_mangle]
pub extern "C" fn program_buffer(side: usize) -> *mut u8 {
    unsafe { bench() }.sides[side].file.as_mut_ptr()
}

#[no_mangle]
pub extern "C" fn input_buffer() -> *mut u8 {
    unsafe { bench() }.input.as_mut_ptr()
}

/// Takes the program written in the buffer of `side`. Returns 1 if it is a valid one.
#[no_mangle]
pub extern "C" fn load(side: usize, file_len: usize) -> u32 {
    let side = &mut unsafe { bench() }.sides[side];
    side.memory.clear();
    side.image = None;
    if file_len > MAX_PROGRAM {
        return 0;
    }
    let Some(header) = side.file[..file_len].first_chunk::<HEADER_LEN>() else { return 0 };
    let Ok(image) = Image::parse(header, file_len) else { return 0 };
    side.file_len = file_len;
    side.image = Some(image);
    1
}

/// Runs both programs. Returns the number of the [`faux_jumeaux_machine::Verdict`], or 255.
#[no_mangle]
pub extern "C" fn duel(input_len: usize, original_steps: u32, total_steps: u32, memory_factor: u32) -> u32 {
    let Bench { sides: [a, b], input } = unsafe { bench() };
    let input = &input[..input_len];
    let limits = Limits { original: original_steps, total: total_steps, memory_factor };
    (b.steps, b.pages, b.exit_code, b.output_len) = (0, 0, 0, 0);

    let (memory, image) = a.rewind();
    let mut machine = Machine::start(memory, &image, input);
    let first_half = run_original(&mut machine, limits);
    (a.steps, a.pages, a.exit_code, a.output_len) = results(&machine);
    match first_half {
        Err(_) => return DOES_NOT_FIT,
        Ok(Some(no_verdict)) => return no_verdict as u32,
        Ok(None) => {}
    }

    let output = a.memory.output(a.output_len);
    let original = Original { steps: a.steps, pages: a.pages, exit_code: a.exit_code, output };
    let (memory, image) = b.rewind();
    let mut machine = Machine::start(memory, &image, input);
    let verdict = run_rewrite(&mut machine, original, limits);
    (b.steps, b.pages, b.exit_code, b.output_len) = results(&machine);
    verdict.map_or(DOES_NOT_FIT, |verdict| verdict as u32)
}

fn results(machine: &Machine) -> (u32, u32, u32, usize) {
    (machine.steps(), machine.pages_written(), machine.exit_code(), machine.output_len())
}

/// Runs only the program of `side`. Returns the number of the [`faux_jumeaux_machine::Stop`].
#[no_mangle]
pub extern "C" fn run(side: usize, input_len: usize, steps: u32) -> u32 {
    let Bench { sides, input } = unsafe { bench() };
    let side = &mut sides[side];
    let (memory, image) = side.rewind();
    let mut machine = Machine::start(memory, &image, &input[..input_len]);
    let stop = machine.run(steps);
    (side.steps, side.pages, side.exit_code, side.output_len) = results(&machine);
    stop as u32
}

#[no_mangle]
pub extern "C" fn steps(side: usize) -> u32 {
    unsafe { bench() }.sides[side].steps
}

/// Instructions of both programs that ran at least once since they were loaded.
#[no_mangle]
pub extern "C" fn reached() -> u32 {
    let sides = &unsafe { bench() }.sides;
    sides.iter().filter_map(|side| side.image.map(|image| side.memory.instructions_reached(&image))).sum()
}

/// Pages of 1 KB the program wrote to.
#[no_mangle]
pub extern "C" fn pages(side: usize) -> u32 {
    unsafe { bench() }.sides[side].pages
}

#[no_mangle]
pub extern "C" fn exit_code(side: usize) -> u32 {
    unsafe { bench() }.sides[side].exit_code
}

#[no_mangle]
pub extern "C" fn output_len(side: usize) -> usize {
    unsafe { bench() }.sides[side].output_len
}

#[no_mangle]
pub extern "C" fn output(side: usize) -> *const u8 {
    unsafe { bench() }.sides[side].memory.output(0).as_ptr()
}
