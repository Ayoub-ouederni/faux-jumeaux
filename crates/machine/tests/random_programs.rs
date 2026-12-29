//! Thousands of random programs, run on the fast machine and on the obvious one.

mod common;
mod reference;
mod wild;

use std::collections::{BTreeMap, BTreeSet};

use common::{open_image, zeroed_memory, Random};
use faux_jumeaux_machine::{Image, Machine, State, Stop, PAGE_SIZE, RAM_PAGES};
use reference::Reference;
use wild::random_program;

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
        let file = random_program(&mut random, 0);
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
        let file = random_program(&mut random, 0);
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
