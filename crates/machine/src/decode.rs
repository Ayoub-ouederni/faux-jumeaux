//! Turns a RISC-V instruction into a form that is quick to run again.

/// One decoded instruction. Register fields are byte offsets into the register file, and writes to
/// the constant register `x0` are sent to a 33rd slot that nobody reads.
///
/// The fields are private to the crate: [`decode`] is the only source of cells, which is what makes
/// the unchecked register accesses of the core sound.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub(crate) op: u8,
    pub(crate) rd: u8,
    pub(crate) rs1: u8,
    pub(crate) rs2: u8,
    /// Immediate value; for jumps and branches, the absolute target (or -1 if misaligned).
    pub(crate) imm: i32,
}

/// Offset of the slot that swallows writes to `x0`.
const DISCARD: u8 = 32 * 4;

impl Cell {
    /// Not decoded yet. Must be all zeroes: memory starts that way for free.
    pub(crate) const EMPTY: Cell = Cell { op: op::EMPTY, rd: 0, rs1: 0, rs2: 0, imm: 0 };
    pub(crate) const ILLEGAL: Cell =
        Cell { op: op::ILLEGAL, rd: DISCARD, rs1: 0, rs2: 0, imm: 0 };
}

/// Operation numbers. `1..=15` are the instructions compiled code uses most; the core looks for them
/// first. The numbers must stay dense for the dispatch to compile to a jump table.
pub(crate) mod op {
    pub const EMPTY: u8 = 0;
    pub const LW: u8 = 1;
    pub const SW: u8 = 2;
    pub const ADD: u8 = 3;
    pub const BNE: u8 = 4;
    pub const BEQ: u8 = 5;
    pub const LBU: u8 = 6;
    pub const SLLI: u8 = 7;
    pub const SRLI: u8 = 8;
    pub const ANDI: u8 = 9;
    pub const LUI: u8 = 10;
    pub const BLTU: u8 = 11;
    pub const BGEU: u8 = 12;
    pub const SB: u8 = 13;
    pub const JALR: u8 = 14;
    pub const ADDI: u8 = 15;
    /// First of the less common ones.
    pub const RARE: u8 = 16;
    pub const BLT: u8 = 16;
    pub const BGE: u8 = 17;
    pub const LB: u8 = 18;
    pub const LH: u8 = 19;
    pub const LHU: u8 = 20;
    pub const SH: u8 = 21;
    pub const SLTI: u8 = 22;
    pub const SLTIU: u8 = 23;
    pub const XORI: u8 = 24;
    pub const ORI: u8 = 25;
    pub const SRAI: u8 = 26;
    pub const SUB: u8 = 27;
    pub const SLL: u8 = 28;
    pub const SLT: u8 = 29;
    pub const SLTU: u8 = 30;
    pub const XOR: u8 = 31;
    pub const SRL: u8 = 32;
    pub const SRA: u8 = 33;
    pub const OR: u8 = 34;
    pub const AND: u8 = 35;
    /// The eight instructions of the M extension follow in `funct3` order.
    pub const MUL: u8 = 36;
    pub const MULH: u8 = 37;
    pub const MULHSU: u8 = 38;
    pub const MULHU: u8 = 39;
    pub const DIV: u8 = 40;
    pub const DIVU: u8 = 41;
    pub const REM: u8 = 42;
    pub const REMU: u8 = 43;
    pub const JAL: u8 = 44;
    pub const ECALL: u8 = 45;
    pub const ILLEGAL: u8 = 46;
}

/// How the immediate value is spread over the instruction.
mod form {
    pub const NONE: u8 = 0;
    /// Loads, `jalr`, arithmetic with a constant.
    pub const I: u8 = 1;
    /// A shift by a constant: only five bits count.
    pub const SHIFT: u8 = 2;
    pub const S: u8 = 3;
    pub const B: u8 = 4;
    pub const U: u8 = 5;
    /// `auipc`: just a constant, once the address is known.
    pub const U_PLUS_PC: u8 = 6;
    pub const J: u8 = 7;
}

/// The operation and the form of an instruction.
#[derive(Clone, Copy)]
struct Kind(u8, u8);

/// Which of four variants the seven highest bits select: 0, 32, 1, or none that exists.
const VARIANTS: [u8; 128] = {
    let mut variants = [3; 128];
    (variants[0x00], variants[0x20], variants[0x01]) = (0, 1, 2);
    variants
};

/// Every instruction, by its opcode, `funct3` and variant.
///
/// The network charges a function for all the code it holds, not for the branches it takes: a `match`
/// here would be paid for in full by each instruction decoded. Looking up a table is ten times cheaper.
const KINDS: [Kind; 1024] = {
    use op::*;
    let mut kinds = [Kind(ILLEGAL, form::NONE); 1024];
    let mut n = 0;
    while n < 1024 {
        let (opcode, funct3, variant) = (n >> 5 << 2 | 3, n >> 2 & 7, n & 3);
        kinds[n] = match (opcode, funct3, variant) {
            (0x37, ..) => Kind(LUI, form::U),
            (0x17, ..) => Kind(LUI, form::U_PLUS_PC),
            (0x6f, ..) => Kind(JAL, form::J),
            (0x67, 0, _) => Kind(JALR, form::I),
            (0x63, 0, _) => Kind(BEQ, form::B),
            (0x63, 1, _) => Kind(BNE, form::B),
            (0x63, 4, _) => Kind(BLT, form::B),
            (0x63, 5, _) => Kind(BGE, form::B),
            (0x63, 6, _) => Kind(BLTU, form::B),
            (0x63, 7, _) => Kind(BGEU, form::B),
            (0x03, 0, _) => Kind(LB, form::I),
            (0x03, 1, _) => Kind(LH, form::I),
            (0x03, 2, _) => Kind(LW, form::I),
            (0x03, 4, _) => Kind(LBU, form::I),
            (0x03, 5, _) => Kind(LHU, form::I),
            (0x23, 0, _) => Kind(SB, form::S),
            (0x23, 1, _) => Kind(SH, form::S),
            (0x23, 2, _) => Kind(SW, form::S),
            (0x13, 0, _) => Kind(ADDI, form::I),
            (0x13, 2, _) => Kind(SLTI, form::I),
            (0x13, 3, _) => Kind(SLTIU, form::I),
            (0x13, 4, _) => Kind(XORI, form::I),
            (0x13, 6, _) => Kind(ORI, form::I),
            (0x13, 7, _) => Kind(ANDI, form::I),
            (0x13, 1, 0) => Kind(SLLI, form::SHIFT),
            (0x13, 5, 0) => Kind(SRLI, form::SHIFT),
            (0x13, 5, 1) => Kind(SRAI, form::SHIFT),
            (0x33, 0, 0) => Kind(ADD, form::NONE),
            (0x33, 0, 1) => Kind(SUB, form::NONE),
            (0x33, 1, 0) => Kind(SLL, form::NONE),
            (0x33, 2, 0) => Kind(SLT, form::NONE),
            (0x33, 3, 0) => Kind(SLTU, form::NONE),
            (0x33, 4, 0) => Kind(XOR, form::NONE),
            (0x33, 5, 0) => Kind(SRL, form::NONE),
            (0x33, 5, 1) => Kind(SRA, form::NONE),
            (0x33, 6, 0) => Kind(OR, form::NONE),
            (0x33, 7, 0) => Kind(AND, form::NONE),
            (0x33, _, 2) => Kind(MUL + funct3 as u8, form::NONE),
            // fence: nothing to order on a machine with a single thread
            (0x0f, 0, _) => Kind(NOTHING, form::NONE),
            (0x73, 0, 0) => Kind(ECALL, form::NONE),
            _ => Kind(ILLEGAL, form::NONE),
        };
        n += 1;
    }
    kinds
};

/// Only in the table: decoded as an addition that has no effect.
const NOTHING: u8 = 47;

/// Decodes the instruction `word` found at address `pc`.
pub(crate) fn decode(word: u32, pc: u32) -> Cell {
    let signed = word as i32;
    let variant = VARIANTS[(word >> 25) as usize] as u32;
    let Kind(op, form) = KINDS[((word >> 2 & 31) << 5 | (word >> 12 & 7) << 2 | variant) as usize];

    // What does not exist, or is not encoded as usual.
    if word & 3 != 3 || op >= op::ECALL {
        return match op {
            op::ECALL if word == 0x73 => Cell { op, rd: DISCARD, ..Cell::EMPTY },
            NOTHING if word & 3 == 3 => Cell { op: op::ADDI, rd: DISCARD, ..Cell::EMPTY },
            _ => Cell::ILLEGAL,
        };
    }

    let register = |shift: u32| (word >> shift & 31) as u8 * 4;
    let (rd, rs1, rs2) = (register(7), register(15), register(20));
    let writes = form != form::S && form != form::B && rd != 0;
    let imm_i = signed >> 20;
    let target = |offset: i32| match (pc as i32).wrapping_add(offset) {
        t if t & 3 == 0 => t,
        _ => -1,
    };
    let imm = match form {
        form::I => imm_i,
        form::SHIFT => imm_i & 31,
        form::S => (signed >> 25) << 5 | (word >> 7 & 31) as i32,
        form::B => {
            let low = (word >> 7 & 1) << 11 | (word >> 25 & 63) << 5 | (word >> 8 & 15) << 1;
            target((signed >> 31) << 12 | low as i32)
        }
        form::U => signed & !0xfff,
        form::U_PLUS_PC => (signed & !0xfff).wrapping_add(pc as i32),
        form::J => {
            let low = word & 0x000f_f000 | (word >> 20 & 1) << 11 | (word >> 21 & 1023) << 1;
            target((signed >> 31) << 20 | low as i32)
        }
        _ => 0,
    };
    Cell { op, rd: if writes { rd } else { DISCARD }, rs1, rs2, imm }
}
