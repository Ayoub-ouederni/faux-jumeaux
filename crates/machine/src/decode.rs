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

/// Decodes the instruction `word` found at address `pc`.
pub(crate) fn decode(word: u32, pc: u32) -> Cell {
    use op::*;

    let signed = word as i32;
    let funct3 = (word >> 12) & 7;
    let funct7 = word >> 25;
    let rd = match (word >> 7) & 31 {
        0 => DISCARD,
        r => r as u8 * 4,
    };
    let rs1 = ((word >> 15) & 31) as u8 * 4;
    let rs2 = ((word >> 20) & 31) as u8 * 4;

    let imm_i = signed >> 20;
    let imm_s = ((signed >> 25) << 5) | ((word >> 7) & 31) as i32;
    let imm_b = ((signed >> 31) << 12)
        | ((((word >> 7) & 1) << 11) | (((word >> 25) & 63) << 5) | (((word >> 8) & 15) << 1))
            as i32;
    let imm_u = (word & 0xffff_f000) as i32;
    let imm_j = ((signed >> 31) << 20)
        | ((word & 0x000f_f000) | (((word >> 20) & 1) << 11) | (((word >> 21) & 1023) << 1))
            as i32;
    let target = |offset: i32| match (pc as i32).wrapping_add(offset) {
        t if t & 3 == 0 => t,
        _ => -1,
    };

    let reg_imm = |op, imm| Cell { op, rd, rs1, rs2: 0, imm };
    let reg_reg = |op| Cell { op, rd, rs1, rs2, imm: 0 };
    let no_result = |op, imm| Cell { op, rd: DISCARD, rs1, rs2, imm };

    match word & 0x7f {
        // lui, auipc: both are just a constant once the address is known
        0x37 => reg_imm(LUI, imm_u),
        0x17 => reg_imm(LUI, imm_u.wrapping_add(pc as i32)),
        0x6f => reg_imm(JAL, target(imm_j)),
        0x67 if funct3 == 0 => reg_imm(JALR, imm_i),
        0x63 => match funct3 {
            0 => no_result(BEQ, target(imm_b)),
            1 => no_result(BNE, target(imm_b)),
            4 => no_result(BLT, target(imm_b)),
            5 => no_result(BGE, target(imm_b)),
            6 => no_result(BLTU, target(imm_b)),
            7 => no_result(BGEU, target(imm_b)),
            _ => Cell::ILLEGAL,
        },
        0x03 => match funct3 {
            0 => reg_imm(LB, imm_i),
            1 => reg_imm(LH, imm_i),
            2 => reg_imm(LW, imm_i),
            4 => reg_imm(LBU, imm_i),
            5 => reg_imm(LHU, imm_i),
            _ => Cell::ILLEGAL,
        },
        0x23 => match funct3 {
            0 => no_result(SB, imm_s),
            1 => no_result(SH, imm_s),
            2 => no_result(SW, imm_s),
            _ => Cell::ILLEGAL,
        },
        0x13 => match (funct3, funct7) {
            (0, _) => reg_imm(ADDI, imm_i),
            (2, _) => reg_imm(SLTI, imm_i),
            (3, _) => reg_imm(SLTIU, imm_i),
            (4, _) => reg_imm(XORI, imm_i),
            (6, _) => reg_imm(ORI, imm_i),
            (7, _) => reg_imm(ANDI, imm_i),
            (1, 0x00) => reg_imm(SLLI, imm_i & 31),
            (5, 0x00) => reg_imm(SRLI, imm_i & 31),
            (5, 0x20) => reg_imm(SRAI, imm_i & 31),
            _ => Cell::ILLEGAL,
        },
        0x33 => match (funct7, funct3) {
            (0x00, 0) => reg_reg(ADD),
            (0x20, 0) => reg_reg(SUB),
            (0x00, 1) => reg_reg(SLL),
            (0x00, 2) => reg_reg(SLT),
            (0x00, 3) => reg_reg(SLTU),
            (0x00, 4) => reg_reg(XOR),
            (0x00, 5) => reg_reg(SRL),
            (0x20, 5) => reg_reg(SRA),
            (0x00, 6) => reg_reg(OR),
            (0x00, 7) => reg_reg(AND),
            (0x01, f) => reg_reg(MUL + f as u8),
            _ => Cell::ILLEGAL,
        },
        // fence: nothing to order on a machine with a single thread
        0x0f => Cell { op: ADDI, rd: DISCARD, rs1: 0, rs2: 0, imm: 0 },
        0x73 if word == 0x73 => no_result(ECALL, 0),
        _ => Cell::ILLEGAL,
    }
}
