//! What it costs to replay a slice, with the compiled contract: of a real program, then of programs made
//! to cost as much as they can. If one of them did not fit in a transaction, a lie about it would be
//! safe from everybody.

mod common;

use common::{asm::*, built, claims::*, input, program, World};
use faux_jumeaux::MAX_PROGRAM;
use faux_jumeaux_machine::slice::{CALL_STEPS, SLICE_STEPS};
use faux_jumeaux_machine::{call, Stop, HEADER_LEN};
use soroban_sdk::{testutils::Address as _, Address};

/// The network allows 400 million, and charges up to 6 % more than what is measured here.
const MOST: i64 = 350_000_000;
/// The network allows 132,096 bytes for a whole transaction.
const MOST_BYTES: usize = 128_000;

struct Cost {
    instructions: i64,
    steps: u32,
    proof: usize,
}

/// Contests one slice of the first program, and says what that costs.
fn cost(original: Vec<u8>, input: &[u8], slice: usize) -> Cost {
    let rewrite = program(&[addi(A0, 0, 7), addi(A7, 0, call::EXIT as i32), ECALL]);
    let case = Case::new(World::compiled(), original, rewrite, input);
    let runs = case.runs();
    let steps = |slices| run(&case.files[0], input, slices).ending.checkpoint.state.steps;
    let claim = case.claim(&runs);
    let end = &runs[0].ending.checkpoint;
    assert_eq!((end.stop, end.state.exit_code()), (Stop::Exit, 0), "after {} steps", end.state.steps);
    let budget = case.world.env.cost_estimate();
    budget.disable_resource_limits();
    let proof = prove(&case.files[0], input, slice);
    let challenger = Address::generate(&case.world.env);
    assert_eq!(case.contest_with(claim, &challenger, slice as u32, &proof), Ok(false));
    Cost {
        instructions: budget.resources().instructions,
        steps: steps(slice + 1) - steps(slice),
        proof: proof.len(),
    }
}

/// Runs these on as many threads as is polite.
fn costs(slice: usize, programs: Vec<(String, Vec<u8>)>) -> Vec<(String, Cost)> {
    let queue = std::sync::Mutex::new(programs.into_iter());
    let done = std::sync::Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| loop {
                let Some((name, file)) = queue.lock().unwrap().next() else { break };
                let cost = cost(file, &[], slice);
                done.lock().unwrap().push((name, cost));
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(_, cost)| -cost.instructions);
    done
}

#[test]
fn every_slice_of_a_real_program_fits_in_a_transaction() {
    let (file, input) = (built("gif-original"), input("porsche.gif"));
    let slices = run(&file, &input, usize::MAX).list.len();
    assert!(slices >= 3);
    for slice in 0..slices - 1 {
        let cost = cost(file.clone(), &input, slice);
        println!("slice {slice}: {} steps, {} M instructions, {} bytes", cost.steps, cost.instructions / 1_000_000, cost.proof);
        assert!(cost.instructions < MOST && cost.proof < MOST_BYTES);
    }
}

const S0: u32 = 8;
const S1: u32 = 9;
const PAGES: i32 = 95;

fn r(f7: u32, f3: u32, rd: u32, a: u32, b: u32) -> u32 {
    f7 << 25 | b << 20 | a << 15 | f3 << 12 | rd << 7 | 0x33
}
fn i(opcode: u32, f3: u32, rd: u32, a: u32, value: i32) -> u32 {
    (value as u32 & 0xfff) << 20 | a << 15 | f3 << 12 | rd << 7 | opcode
}
fn store(f3: u32, offset: i32) -> u32 {
    sw(S1, T0, offset) & !(7 << 12) | f3 << 12
}
/// Branches to the next instruction, taken or not.
fn branch(f3: u32, a: u32, b: u32) -> u32 {
    bne(a, b, 1) & !(7 << 12) | f3 << 12
}

/// Every kind of instruction that behaves differently in the machine. T0 points into the stack, S0 is not
/// zero, T1 is a long divisor.
fn kinds() -> Vec<(&'static str, u32)> {
    vec![
        ("lw", i(3, 2, S0, T0, 0)),
        ("lw across pages", i(3, 2, S0, T0, 1022)),
        ("lh", i(3, 1, S0, T0, 2)),
        ("lhu", i(3, 5, S0, T0, 2)),
        ("lb", i(3, 0, S0, T0, 1)),
        ("lbu", lbu(S0, T0, 0)),
        ("sw", store(2, 4)),
        ("sw across pages", store(2, 1022)),
        ("sh", store(1, 6)),
        ("sb", store(0, 9)),
        ("add", r(0, 0, S1, S1, T1)),
        ("addi", addi(S1, S1, 1)),
        ("slli", i(0x13, 1, S1, S1, 3)),
        ("srai", i(0x13, 5, S1, S1, 0x403)),
        ("slti", i(0x13, 2, S1, S1, 3)),
        ("lui", lui(S1, 0x1234_5000)),
        ("xor", r(0, 4, S1, S1, T1)),
        ("sra", r(0x20, 5, S1, S1, T1)),
        ("sltu", r(0, 3, S1, S1, T1)),
        ("mulh", r(1, 1, S1, T1, S1)),
        ("mulhsu", r(1, 2, S1, T1, S1)),
        ("div", r(1, 4, S1, S1, T1)),
        ("divu", r(1, 5, S1, S1, T1)),
        ("rem", r(1, 6, S1, S1, T1)),
        ("bne not taken", branch(1, 0, 0)),
        ("blt not taken", branch(4, 0, 0)),
        ("beq taken", branch(0, 0, 0)),
        ("bge taken", branch(5, 0, 0)),
        ("jal", jump(1)),
        ("jal with a link", jump(1) | S1 << 7),
    ]
}

/// Visits pages as far from each other as possible, then goes through `length` instructions made of `body`,
/// until about `total` steps, a call counting for twenty.
fn dear(total: u32, prologue: &[u32], body: &[u32], length: usize) -> Vec<u8> {
    let (step, left) = (28, 29);
    let mut code = vec![lui(step, 168 << 10)];
    let around = code.len();
    // Something to show on each page.
    code.extend([lui(T0, 0x1_2000), addi(T1, 0, PAGES), sw(T1, T0, 16), r(0, 0, T0, T0, step), addi(T1, T1, -1), bne(T1, 0, -3)]);
    code.extend([lui(T0, 0x1_2000), addi(T1, 0, 0x7f3), addi(S0, 0, 1)]);
    code.extend(prologue);
    code.extend(body.iter().cycle().take(length));
    // Counts the rounds in memory, which keeps no register busy.
    let calls = body.iter().cycle().take(length).filter(|word| **word == ECALL).count();
    let round = code.len() - around + 5 + calls * CALL_STEPS as usize;
    code.extend([i(3, 2, left, T0, 32), addi(left, left, 1), sw(left, T0, 32)]);
    code.extend([lui(T1, (total / round as u32 + 2) & !0xfff), addi(T1, T1, (total as i32 / round as i32 + 2) & 0x7ff)]);
    code.push(bne(left, T1, 2));
    code.push(jump(3));
    code.push(jump(around as i32 - code.len() as i32));
    code.push(EBREAK);
    code.extend([addi(A0, 0, 0), addi(A7, 0, call::EXIT as i32), ECALL]);
    let mut file = program(&code);
    // The usual address of the data is inside a program this long.
    file[8..12].copy_from_slice(&0x1_1000u32.to_le_bytes());
    file
}

/// As much code as a program can have.
const LONGEST: usize = (MAX_PROGRAM as usize - HEADER_LEN) / 4 - 64;

/// The dearest pairs that the test below finds, together with everything else that makes a slice dear: all
/// the pages it may visit, scattered and all to be shown, and the largest program, to be decoded again.
#[test]
fn the_dearest_slices_fit_in_a_transaction() {
    let kinds = kinds();
    let kind = |name| kinds.iter().find(|(n, _)| *n == name).unwrap().1;
    let two_slices = 2 * SLICE_STEPS + 40_000;
    let mut programs = vec![];
    for (a, b) in [("sh", "sw across pages"), ("sw", "sh"), ("lh", "sw across pages")] {
        programs.push((format!("{a}, {b}"), dear(two_slices, &[], &[kind(a), kind(b)], LONGEST)));
    }
    let calls = |which: u32, bytes: i32| [addi(A7, 0, which as i32), lui(A0, 0x1_2000), addi(A1, 0, bytes)];
    programs.push(("empty reads".into(), dear(two_slices, &calls(call::READ, 0), &[ECALL, lui(A0, 0x1_2000)], LONGEST)));
    programs.push(("short writes".into(), dear(two_slices, &calls(call::WRITE, 1), &[ECALL], 2_500)));
    // All the output a run can have, or nearly, and the dearest pair in between.
    let write = [&calls(call::WRITE, 1_500)[..], &[ECALL]].concat();
    programs.push(("long writes".into(), dear(two_slices, &write, &[kind("sh"), kind("sw")], LONGEST)));
    programs.push(("empty writes".into(), dear(two_slices, &calls(call::WRITE, 0), &[ECALL], LONGEST)));
    let made = programs.clone();
    let costs = costs(1, programs);
    for (name, cost) in &costs {
        println!("{name}: {} steps, {:.1} M instructions, {} bytes", cost.steps, cost.instructions as f64 / 1e6, cost.proof);
    }
    assert!(costs.iter().all(|(_, cost)| cost.instructions < MOST && cost.proof < MOST_BYTES), "too dear");

    // The dearest of all is replayed on the test network too, by tools/evidence.mjs.
    let (_, dearest) = made.iter().find(|(name, _)| *name == costs[0].0).unwrap();
    let kept = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/dearest.fj");
    if std::env::var_os("FJ_UPDATE").is_some() {
        std::fs::write(kept, dearest).unwrap();
    }
    assert!(std::fs::read(kept).is_ok_and(|file| file == *dearest), "another slice is the dearest: run this with FJ_UPDATE=1");
}

/// Finds the dearest pair of instructions. The machine keeps going fast through instructions of one kind,
/// so what costs most is to change kind at every step.
#[test]
#[ignore = "two minutes; run it after changing the machine"]
fn every_pair_of_instructions() {
    let kinds = kinds();
    let mut programs = vec![];
    for (n, (a, first)) in kinds.iter().enumerate() {
        for (b, second) in &kinds[n + 1..] {
            programs.push((format!("{a}, {b}"), dear(SLICE_STEPS * 21 / 20, &[], &[*first, *second], 1_000)));
        }
    }
    let costs = costs(0, programs);
    for (name, cost) in &costs[..12] {
        println!("{:.1} M instructions, {} steps: {name}", cost.instructions as f64 / 1e6, cost.steps);
    }
}
