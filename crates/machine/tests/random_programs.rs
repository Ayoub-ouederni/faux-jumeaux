//! Thousands of random programs, run on the fast machine and on the obvious one.

mod common;
mod reference;

use std::collections::{BTreeMap, BTreeSet};

use common::{image_file, open_image, zeroed_memory, Random};
use faux_jumeaux_machine::{Image, Machine, State, Stop, PAGE_SIZE, RAM_PAGES, RAM_SIZE};
use reference::Reference;

/// A random program that has a fair chance of living for a while: mostly valid instructions, jumps
/// that stay close, addresses that often fall inside memory, and now and then plain garbage.
fn random_program(random: &mut Random) -> Vec<u8> {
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
    let code: Vec<u8> = code.iter().flat_map(|w| w.to_le_bytes()).collect();
    let data: Vec<u8> = (0..random.below(200)).map(|_| random.next() as u8).collect();
    image_file(&code, 0x3000, &data)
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
            _ => near << 20 | 0x13 | 11 << 7,
        },
    }
}

fn same_state(fast: &State, slow: &Reference) {
    assert_eq!(fast.registers[1..], slow.x[1..], "registers");
    assert_eq!(fast.pc, slow.pc, "pc");
    assert_eq!(fast.steps, slow.steps, "steps");
}

#[test]
fn the_fast_machine_agrees_with_the_obvious_one() {
    let mut random = Random::new(1);
    let mut memory = zeroed_memory();
    let mut endings = BTreeMap::new();
    for round in 0..common::rounds(12_000) {
        let file = random_program(&mut random);
        let input: Vec<u8> = (0..random.below(300)).map(|_| random.next() as u8).collect();
        let (image, body) = open_image(&file);
        let allowance = random.below(5_000) as u32;

        memory.load(&image, body);
        let mut fast = Machine::start(&mut memory, &image, &input);
        let mut slow = Reference::start(&image, body, &input);
        let (fast_stop, slow_stop) = (fast.run(allowance), slow.run(allowance));

        assert_eq!(fast_stop, slow_stop, "round {round}");
        same_state(&fast.state(), &slow);
        assert_eq!(fast.output(), slow.output, "output, round {round}");
        // Every write must have been recorded, or a run cut in two would lose it.
        let touched: BTreeSet<usize> = (0..RAM_PAGES).filter(|&page| memory.is_touched(page)).collect();
        assert_eq!(touched, slow.written, "pages written, round {round}");
        assert_eq!(memory.pages_touched() as usize, touched.len());
        let same = |page| memory.page(page) == &slow.ram[page * PAGE_SIZE..][..PAGE_SIZE];
        // Looking at all 16 MB takes longer than the run: do that once in a while only.
        if round % 500 == 0 {
            assert!((0..RAM_PAGES).all(same), "round {round}");
        }
        assert!(touched.into_iter().all(same), "round {round}");
        memory.unload(&image);
        *endings.entry(format!("{fast_stop:?}")).or_insert(0) += 1;
    }
    println!("{endings:?}");
    for expected in ["Exit", "Paused", "BadAccess", "BadJump", "BadInstruction", "StackFull"] {
        assert!(endings.contains_key(expected), "no random program ended with {expected}: {endings:?}");
    }
}

#[test]
fn cutting_a_run_anywhere_changes_nothing() {
    let mut random = Random::new(2);
    let (mut whole_memory, mut cut_memory) = (zeroed_memory(), zeroed_memory());
    for round in 0..common::rounds(4_000) {
        let file = random_program(&mut random);
        let input: Vec<u8> = (0..random.below(300)).map(|_| random.next() as u8).collect();
        let (image, body) = open_image(&file);
        let limit = 20_000;

        whole_memory.load(&image, body);
        let mut whole = Machine::start(&mut whole_memory, &image, &input);
        let whole_stop = whole.run(limit);

        let mut state = None;
        let mut saved: Vec<(usize, Vec<u8>)> = vec![];
        let mut output = vec![];
        let cut_stop = loop {
            let (stop, after) = {
                restore(&mut cut_memory, &image, body, &saved, &output);
                let mut machine = match &state {
                    None => Machine::start(&mut cut_memory, &image, &input),
                    Some(state) => Machine::resume(&mut cut_memory, &image, &input, state).unwrap(),
                };
                let slice = 1 + random.below(3_000) as u32;
                let stop = machine.run(slice.min(limit - machine.steps()));
                (stop, machine.state())
            };
            output = cut_memory.output(after.output_len as usize).to_vec();
            for page in (0..RAM_PAGES).filter(|&p| cut_memory.is_touched(p)) {
                saved.retain(|(p, _)| *p != page);
                saved.push((page, cut_memory.page(page).to_vec()));
            }
            // Another transaction starts from a blank memory.
            cut_memory.unload(&image);
            saved.iter().for_each(|(page, _)| cut_memory.page_mut(*page).fill(0));
            state = Some(after);
            if stop != Stop::Paused || after.steps > limit {
                break stop;
            }
        };
        assert_eq!(whole_stop, cut_stop, "round {round}");
        assert_eq!(whole.state(), state.unwrap(), "round {round}");
        assert_eq!(whole.output(), output, "round {round}");
        let written: Vec<_> = (0..RAM_PAGES).filter(|&page| whole_memory.is_touched(page)).collect();
        saved.sort();
        assert!(saved.iter().map(|(page, _)| page).eq(&written), "round {round}");
        assert!(saved.iter().all(|(page, bytes)| whole_memory.page(*page) == bytes), "round {round}");
        whole_memory.unload(&image);
    }
}

fn restore(
    memory: &mut faux_jumeaux_machine::Memory,
    image: &Image,
    body: &[u8],
    pages: &[(usize, Vec<u8>)],
    output: &[u8],
) {
    memory.load(image, body);
    for (page, bytes) in pages {
        memory.page_mut(*page).copy_from_slice(bytes);
    }
    memory.output_mut()[..output.len()].copy_from_slice(output);
}
