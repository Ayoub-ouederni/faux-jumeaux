//! Limits, each tried on both sides. A machine that is wrong by one somewhere else than on the network could be
//! made to disagree with it.

mod common;

use common::{image_file, open_image, words, zeroed_memory};
use faux_jumeaux_machine::slice::{
    longest_rewrite, rule_on_endings, starting_hash, Ending, Hash, Sha256, Tracer, CALL_STEPS, CHECKPOINT_LEN, DEPTH,
    MAX_PROOF, MAX_SIBLINGS, SLICE_PAGES, SLICE_STEPS,
};
use faux_jumeaux_machine::{
    call, first_difference, uses_too_much_memory, Machine, Memory, State, Stop, Verdict, HEADER_LEN, MAX_CODE,
    MAX_INPUT, MAX_OUTPUT, MAX_PROGRAM, MAX_TRANSFER, MINIMUM_ALLOWANCE, MINIMUM_MEMORY, MIN_STACK, PAGE_SIZE,
    RAM_PAGES, RAM_SIZE, SLOWDOWN,
};
use sha2::Digest;

struct Sha;
impl Sha256 for Sha {
    fn sha256(&self, bytes: &[u8]) -> Hash {
        sha2::Sha256::digest(bytes).into()
    }
}

const SP: u32 = 2;
const T0: u32 = 5;
const A0: u32 = 10;
const A1: u32 = 11;
const A7: u32 = 17;
const ECALL: u32 = 0x73;

/// `rd = rs + value`.
fn addi(rd: u32, rs: u32, value: i32) -> u32 {
    (value as u32) << 20 | rs << 15 | rd << 7 | 0x13
}

fn lui(rd: u32, value: u32) -> u32 {
    value | rd << 7 | 0x37
}

/// Jumps this many bytes further.
fn jump(offset: u32) -> u32 {
    (offset >> 1 & 1023) << 21 | 0x6f
}

const EXIT: [u32; 2] = [addi_exit(), ECALL];
const fn addi_exit() -> u32 {
    call::EXIT << 20 | A7 << 7 | 0x13
}

/// Where the programs below keep their data.
const DATA: u32 = 0x1000;

fn program(code: &[u32]) -> Vec<u8> {
    image_file(&words(code), DATA, &[])
}

/// Runs to the end. Returns why it stopped and the state.
fn run(file: &[u8], allowance: u32) -> (Stop, State) {
    let (image, body) = open_image(file);
    let mut memory = zeroed_memory();
    memory.load(&image, body);
    let mut machine = Machine::start(&mut memory, &image, &[]);
    (machine.run(allowance), machine.state())
}

/// These numbers are part of the rules. With others, the contract online and this machine would not agree.
#[test]
fn the_numbers_everybody_agreed_on() {
    assert_eq!((RAM_SIZE, RAM_PAGES, PAGE_SIZE), (16_777_216, 16_384, 1_024));
    assert_eq!((MAX_CODE, MIN_STACK, MAX_PROGRAM, MAX_INPUT), (65_536, 1_024, 65_000, 60_000));
    assert_eq!((MAX_OUTPUT, MAX_TRANSFER), (131_072, 65_536));
    assert_eq!((SLOWDOWN, MINIMUM_ALLOWANCE, MINIMUM_MEMORY), (4, 200_000, 512));
    assert_eq!((SLICE_STEPS, SLICE_PAGES, CALL_STEPS, DEPTH, MAX_SIBLINGS), (600_000, 96, 19, 14, 1_344));
    assert_eq!((CHECKPOINT_LEN, MAX_PROOF), (180, 180 + 1_024 + 2 + 96 * 1_026 + 32 * 1_344));
}

/// One bit away from an instruction, there is often none.
#[test]
fn what_is_almost_an_instruction_is_not_one() {
    let stop = |word: u32| run(&program(&[word, EXIT[0], EXIT[1]]), 100).0;
    let (fence, add, slli) = (0x0ff0_000f, 0x0073_02b3, 0x0032_9293);
    for good in [fence, add, slli, addi(T0, T0, 1), lui(T0, DATA), jump(4)] {
        assert_eq!(stop(good), Stop::Exit, "{good:#x}");
        // Words that do not end with two ones are the compressed instructions of other machines.
        for low in 0..3 {
            assert_eq!(stop(good & !3 | low), Stop::BadInstruction, "{good:#x} with {low} at the end");
        }
    }
    let (ebreak, fence_i, add_with_a_strange_top) = (0x10_0073, 0x100f, add | 2 << 25);
    for bad in [ebreak, ECALL | T0 << 7, ECALL | T0 << 15, ECALL & !1, fence_i, add_with_a_strange_top, slli | 1 << 25, 0, u32::MAX] {
        assert_eq!(stop(bad), Stop::BadInstruction, "{bad:#x}");
    }
}

/// RISC-V counts jumps by two bytes, and instructions have four here.
#[test]
fn a_jump_between_two_instructions_goes_nowhere() {
    let branch = |offset: u32| (offset >> 1 & 15) << 8 | 0x63;
    for crooked in [jump(2), jump(6), jump(10), branch(2), branch(6)] {
        let code = [addi(T0, 0, 1), crooked, addi(0, 0, 0), addi(0, 0, 0), addi(0, 0, 0), EXIT[0], EXIT[1]];
        let (stop, state) = run(&program(&code), 100);
        assert_eq!((stop, state.pc), (Stop::BadJump, 4), "{crooked:#x}");
    }
    for straight in [jump(4), jump(8), branch(4), branch(8)] {
        assert_eq!(run(&program(&[straight, addi(0, 0, 0), EXIT[0], EXIT[1]]), 100).0, Stop::Exit);
    }
}

#[test]
fn only_a_jump_can_pause_a_run() {
    let straight = program(&[addi(0, 0, 0), addi(0, 0, 0), EXIT[0], EXIT[1]]);
    assert_eq!(run(&straight, 0).0, Stop::Exit);
    // The jump is the second step.
    let jumps = program(&[addi(0, 0, 0), jump(4), EXIT[0], EXIT[1]]);
    let (stop, state) = run(&jumps, 1);
    assert_eq!((stop, state.pc, state.steps), (Stop::Paused, 8, 2));
    assert_eq!(run(&jumps, 2).0, Stop::Exit);
}

#[test]
fn a_stack_is_full_when_it_leaves_its_place() {
    // With the stack pointer there, reads outside memory.
    let blamed = |sp: u32| {
        let low = (sp << 20) as i32 >> 20;
        let read = (-4i32 as u32) << 20 | 2 << 12 | T0 << 7 | 0x03;
        run(&program(&[lui(SP, sp.wrapping_sub(low as u32)), addi(SP, SP, low), read, EXIT[0], EXIT[1]]), 100).0
    };
    let (code, end) = (20, RAM_SIZE as u32);
    for (sp, stop) in [(code, Stop::BadAccess), (code - 1, Stop::StackFull), (end, Stop::BadAccess), (end + 1, Stop::StackFull)] {
        assert_eq!(blamed(sp), stop, "{sp}");
    }
}

#[test]
fn a_state_no_run_can_be_in_is_refused() {
    let file = program(&[addi(0, 0, 0), addi(0, 0, 0), EXIT[0], EXIT[1]]);
    let (image, body) = open_image(&file);
    let mut memory = zeroed_memory();
    memory.load(&image, body);
    let input = [7; 3];
    let start = Machine::start(&mut memory, &image, &input).state();
    let mut accepted = |change: fn(&mut State)| {
        let mut state = start;
        change(&mut state);
        Machine::resume(&mut memory, &image, &input, &state).is_some()
    };
    assert!(accepted(|state| state.pc = 12) && !accepted(|state| state.pc = 16));
    assert!(!accepted(|state| state.pc = 2) && !accepted(|state| state.pc = 5));
    assert!(accepted(|state| state.input_pos = 3) && !accepted(|state| state.input_pos = 4));
    assert!(accepted(|state| state.output_len = MAX_OUTPUT as u32) && !accepted(|state| state.output_len = MAX_OUTPUT as u32 + 1));
}

/// What a search relies on when it runs the same program thousands of times.
#[test]
fn a_memory_can_be_used_again() {
    let is_blank = |memory: &Memory| (0..RAM_PAGES).all(|page| memory.page(page).iter().all(|byte| *byte == 0));
    // Writes over its own data and to a page far away, and leaves an instruction out.
    let store = |base: u32| T0 << 20 | base << 15 | 2 << 12 | 0x23;
    let code = [lui(T0, DATA), store(T0), jump(8), addi(0, 0, 0), lui(T0, 0x5_0000), store(T0), EXIT[0], EXIT[1]];
    let file = image_file(&words(&code), DATA, &[9; 2_000]);
    let (image, body) = open_image(&file);
    let mut memory = zeroed_memory();
    memory.load(&image, body);
    for _ in 0..2 {
        assert_eq!(Machine::start(&mut memory, &image, &[]).run(100), Stop::Exit);
        assert_eq!(memory.touched_pages().collect::<Vec<_>>(), [4, 0x140]);
        assert_eq!(memory.instructions_reached(&image), 7);
        assert_ne!(memory.page(4)[..4], [9; 4]);
        memory.rewind(&image, body);
        assert_eq!((memory.pages_touched(), memory.page(4)), (0, &[9; PAGE_SIZE][..]));
        assert!(memory.page(0x140).iter().all(|byte| *byte == 0));
    }
    Machine::start(&mut memory, &image, &[]).run(100);
    memory.forget_touched();
    assert_eq!(memory.pages_touched(), 0);
    assert_ne!(memory.page(4)[..4], [9; 4], "what was written stays");
    memory.clear();
    assert!(is_blank(&memory) && memory.instructions_reached(&image) == 0);
}

#[test]
fn the_first_difference_is_where_it_is() {
    let bytes: Vec<u8> = (0..40).collect();
    assert_eq!(first_difference(&bytes, &bytes), None);
    for at in 0..40 {
        let mut other = bytes.clone();
        other[at] ^= 1;
        assert_eq!(first_difference(&bytes, &other), Some(at));
        assert_eq!(first_difference(&bytes, &bytes[..at]), Some(at));
        assert_eq!(first_difference(&bytes[..at], &bytes), Some(at));
    }
}

#[test]
fn the_memory_clause_allows_exactly_what_it_says() {
    let too_much = |factor, original, pages| uses_too_much_memory(factor, original, Stop::Exit, pages);
    assert!(!too_much(2, 300, 600) && too_much(2, 300, 601));
    assert!(!too_much(1, 1, 512) && too_much(1, 1, 513));
    assert!(!too_much(0, 1, RAM_PAGES as u32));
}

/// The end of a run that writes this many bytes.
fn ending(bytes: i32) -> Ending {
    let write = [lui(A0, DATA), addi(A1, 0, bytes), addi(A7, 0, call::WRITE as i32), ECALL, addi(A0, 0, 0)];
    let file = image_file(&words(&[&write[..], &EXIT].concat()), DATA, &[5; 2_000]);
    let (image, body) = open_image(&file);
    // SAFETY: the documentation of `Tracer` allows it.
    let mut tracer = unsafe { Box::<Tracer>::new_zeroed().assume_init() };
    tracer.begin(&Sha, &image, body);
    tracer.slice(&Sha, &image, &[]);
    assert_eq!(tracer.ending().checkpoint.stop, Stop::Exit);
    tracer.ending()
}

#[test]
fn a_long_run_is_judged_at_the_step() {
    assert_eq!([0, 50_000, 50_001, u32::MAX].map(longest_rewrite), [216_384, 216_384, 216_388, u32::MAX]);
    let end = ending(3);
    let steps = end.checkpoint.state.steps;
    let judge = |max_steps, rewrite_steps| {
        let mut rewrite = end;
        rewrite.checkpoint.state.steps = rewrite_steps;
        rule_on_endings(&end, &rewrite, max_steps, 0)
    };
    assert_eq!(judge(steps, steps), Some(Verdict::Same));
    assert_eq!(judge(steps - 1, steps), Some(Verdict::OriginalTooLong));
    assert_eq!(judge(steps, longest_rewrite(steps)), Some(Verdict::Same));
    assert_eq!(judge(steps, longest_rewrite(steps) + 1), Some(Verdict::RewriteTooSlow));
}

#[test]
fn a_long_run_is_judged_on_all_it_shows() {
    let end = ending(3);
    let changes: [fn(&mut Ending); 4] = [
        |other| other.checkpoint.state.registers[A0 as usize] = 1,
        |other| other.checkpoint.state.output_len += 1,
        |other| other.checkpoint.output[31] ^= 1,
        |other| other.output_end[31] ^= 1,
    ];
    for change in changes {
        let mut other = end;
        change(&mut other);
        assert_eq!(rule_on_endings(&end, &other, u32::MAX, 0), Some(Verdict::DifferentOutput));
    }
    // What a program leaves in its memory and in its other registers is its own business.
    let mut other = end;
    (other.memory[0], other.checkpoint.state.registers[8]) = (1, 1);
    assert_eq!(rule_on_endings(&end, &other, u32::MAX, 0), Some(Verdict::Same));
}

/// The fingerprint of an output, worked out by hand: a chain of its blocks of 1 KB, then the rest.
#[test]
fn an_output_has_the_fingerprint_we_document() {
    let rest = |bytes: &[u8]| Sha.sha256(&[&[4], bytes].concat());
    let node = |left: &[u8], right: &[u8]| Sha.sha256(&[&[2], left, right].concat());
    assert_eq!(ending(3).output(&Sha), node(&[0; 32], &rest(&[5; 3])));
    let block = Sha.sha256(&[&[3], &[0; 32][..], &[5; 1_024]].concat());
    assert_eq!(ending(1_500).output(&Sha), node(&block, &rest(&[5; 476])));
}

/// As much data as a file can hold, on as many pages as it can be.
#[test]
fn the_largest_program_has_a_fingerprint() {
    let file = image_file(&words(&[ECALL]), 0x10_03f0, &vec![1; MAX_PROGRAM - HEADER_LEN - 4]);
    let (image, body) = open_image(&file);
    let mut memory = zeroed_memory();
    memory.load(&image, body);
    // SAFETY: the documentation of `Tracer` allows it.
    let mut tracer = unsafe { Box::<Tracer>::new_zeroed().assume_init() };
    assert_eq!(starting_hash(&Sha, &image, &memory), tracer.begin(&Sha, &image, body));
}
