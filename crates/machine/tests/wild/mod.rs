//! Makes programs up.

use faux_jumeaux_machine::RAM_SIZE;

use crate::common::{image_file, words, Random};

/// A random program that has a fair chance of living for a while: mostly valid instructions, jumps
/// that stay close, addresses that often fall inside memory, and now and then plain garbage. The code has at
/// least `code_len` bytes: what is missing is filled with zeroes, which are not an instruction.
pub fn random_program(random: &mut Random, code_len: usize) -> Vec<u8> {
    let count = 24 + random.below(120);
    let mut code = vec![];
    // Give the registers interesting values first.
    for register in [5, 6, 7, 8, 9, 18] {
        let value = interesting_value(random);
        set_register(&mut code, register, value);
    }
    while code.len() < count {
        let at = code.len() as i32;
        if random.below(16) == 0 {
            // A call that has a chance of making sense.
            set_register(&mut code, 10, interesting_value(random));
            set_register(&mut code, 11, random.below(1_500) as u32);
            set_register(&mut code, 17, random.below(3) as u32);
            code.push(0x73);
        } else {
            code.push(random_instruction(random, at, count as i32));
        }
    }
    code.resize(code.len().max(code_len / 4), 0);
    let data: Vec<u8> = (0..random.below(200)).map(|_| random.next() as u8).collect();
    image_file(&words(&code), 0x3000, &data)
}

/// Limits of numbers, of the code, of pages and of memory: where mistakes hide.
fn interesting_value(random: &mut Random) -> u32 {
    let edge = *random.pick(&[0, 1, 0x7fff_ffff, 0x8000_0000, 0x3000, 0x3400, RAM_SIZE as u32 - 4, RAM_SIZE as u32]);
    match random.below(4) {
        0 => random.next() as u32,
        1 => edge,
        _ => (edge + random.below(9) as u32).wrapping_sub(4),
    }
}

/// `lui` then `addi`; the upper part makes up for the sign of the lower one.
fn set_register(code: &mut Vec<u32>, register: u32, value: u32) {
    code.push((value.wrapping_add(0x800) & 0xffff_f000) | register << 7 | 0x37);
    code.push((value & 0xfff) << 20 | register << 15 | register << 7 | 0x13);
}

fn random_instruction(random: &mut Random, at: i32, count: i32) -> u32 {
    let registers = [0, 1, 2, 5, 6, 7, 8, 9, 10, 11, 17, 18];
    let (rd, rs1, rs2) =
        (*random.pick(&registers), *random.pick(&registers), *random.pick(&registers));
    let f3 = random.below(8) as u32;
    let near = random.below(64) as u32;
    let offset = (random.below(count as usize) as i32 - at) * 4;
    match random.below(24) {
        0..=5 => {
            let f7 = *random.pick(&[0, 0, 32, 1, 1]);
            f7 << 25 | rs2 << 20 | rs1 << 15 | f3 << 12 | rd << 7 | 0x33
        }
        6..=9 => {
            let imm = match f3 {
                1 => near & 31,
                5 => near & 31 | (near & 32) << 5,
                _ => *random.pick(&[0, 1, 2, 3, 4, 0xfff, 0xffe, near]),
            };
            imm << 20 | rs1 << 15 | f3 << 12 | rd << 7 | 0x13
        }
        // Loads and stores, half of them around the start of the data.
        10..=12 => {
            let f3 = *random.pick(&[0, 1, 2, 4, 5]);
            let base = *random.pick(&[2, rs1, rs1]);
            let near = *random.pick(&[0, 0xfff, near]);
            near << 20 | base << 15 | f3 << 12 | rd << 7 | 0x03
        }
        13..=15 => {
            let f3 = random.below(3) as u32;
            let base = *random.pick(&[2, rs1, rs1]);
            let near = *random.pick(&[0, 0xfff, near]);
            (near >> 5) << 25 | rs2 << 20 | base << 15 | f3 << 12 | (near & 31) << 7 | 0x23
        }
        16..=18 => {
            let o = offset as u32;
            let f3 = *random.pick(&[0, 1, 4, 5, 6, 7]);
            (o >> 12 & 1) << 31 | (o >> 5 & 63) << 25 | rs2 << 20 | rs1 << 15 | f3 << 12
                | (o >> 1 & 15) << 8 | (o >> 11 & 1) << 7 | 0x63
        }
        19 => {
            let o = offset as u32;
            (o >> 20 & 1) << 31 | (o >> 1 & 1023) << 21 | (o >> 11 & 1) << 20
                | (o >> 12 & 255) << 12 | rd << 7 | 0x6f
        }
        20 => random.next() as u32 & 0xffff_f000 | rd << 7 | *random.pick(&[0x37, 0x17]),
        21 => rs1 << 15 | rd << 7 | 0x67,
        // A call number, then the call.
        22 => match random.below(2) {
            0 => 0x73,
            _ => (random.below(5) as u32) << 20 | 17 << 7 | 0x13,
        },
        _ => match random.below(8) {
            0 => random.next() as u32,
            // `fence`, which has nothing to do, and `fence.i`, which this processor does not have.
            1 => random.next() as u32 & 0xffff_8f80 | (random.below(2) as u32) << 12 | 0x0f,
            _ => near << 20 | 0x13 | 11 << 7,
        },
    }
}
