//! One test per line of the table of verdicts: who gets paid, and above all who does not.

mod common;

use common::{asm::*, echo_but_on_42, echo_with, fill, World, AMOUNT, DELAY};
use faux_jumeaux::{Error, Report, Status, Verdict};
use faux_jumeaux_machine::{call, MINIMUM_MEMORY, RAM_PAGES};

const REWARD: i128 = AMOUNT * 6 / 10;

/// Claims that the two programs disagree on `input`. Returns the report and whether money moved.
fn claim(original: &[u8], rewrite: &[u8], input: &[u8]) -> (Report, bool) {
    claim_with_clause(0, original, rewrite, input)
}

/// The same, in a pact with a memory clause.
fn claim_with_clause(factor: u32, original: &[u8], rewrite: &[u8], input: &[u8]) -> (Report, bool) {
    let world = World::new();
    let mut terms = world.terms(original, rewrite);
    terms.memory_factor = factor;
    let pact = world.propose(&terms);
    world.contract.accept(&pact);
    let before = world.balances();
    world.commit(pact, &world.hunter, input);
    world.wait(DELAY);
    let report = world.contract.reveal(&pact, &world.hunter, &world.salt(), &world.bytes(input));
    let after = world.balances();

    assert_eq!(before.iter().sum::<i128>(), after.iter().sum::<i128>(), "money appeared or vanished");
    let status = world.contract.pact(&pact).status;
    if report.difference {
        assert_eq!(status, Status::Paid);
        assert_eq!(after, [before[0] + AMOUNT - REWARD, before[1], before[2] + REWARD, 0]);
    } else {
        assert_eq!(status, Status::Open);
        assert_eq!(after, before);
    }
    (report, after != before)
}

fn echo() -> Vec<u8> {
    echo_with(&[])
}

/// Same answers as the echo, but another file.
fn echo_rewritten() -> Vec<u8> {
    echo_with(&[addi(0, 0, 0)])
}

fn ask(number: u32) -> [u32; 2] {
    [addi(A7, 0, number as i32), ECALL]
}

#[test]
fn same_answers_are_not_paid() {
    let (report, paid) = claim(&echo(), &echo_rewritten(), &[42]);
    assert_eq!((report.verdict, paid), (Verdict::Same, false));
    assert_eq!(report.original.output, report.rewrite.output);
    assert_eq!(report.first_difference, None);
}

#[test]
fn a_different_output_is_paid() {
    let rewrite = echo_but_on_42(&[addi(T0, 0, 43)]);
    assert_eq!(claim(&echo(), &rewrite, &[41]).0.verdict, Verdict::Same);
    let (report, paid) = claim(&echo(), &rewrite, &[42]);
    assert_eq!((report.verdict, paid), (Verdict::DifferentOutput, true));
    assert_eq!(report.first_difference, Some(0));
}

#[test]
fn a_different_exit_code_is_paid() {
    let exit = |code| [addi(A0, 0, code), addi(A7, 0, call::EXIT as i32), ECALL];
    for (one, other) in [(2, 1), (0, 1), (1, 0)] {
        let (report, paid) = claim(&echo_but_on_42(&exit(one)), &echo_but_on_42(&exit(other)), &[42]);
        assert_eq!((report.verdict, paid), (Verdict::DifferentOutput, true));
        assert_eq!((report.original.exit_code, report.rewrite.exit_code), (one as u32, other as u32));
        // The outputs themselves are equal: both empty.
        assert_eq!(report.first_difference, None);
    }
    let longer = [&[addi(0, 0, 0)][..], &exit(3)].concat();
    assert_eq!(claim(&echo_but_on_42(&exit(3)), &echo_but_on_42(&longer), &[42]).0.verdict, Verdict::Same);
}

#[test]
fn a_rewrite_that_crashes_is_paid() {
    let crashes = [
        vec![EBREAK],
        vec![0],                               // not an instruction
        vec![lui(T1, 0x400_0000), sw(0, T1, 0)], // outside memory
        vec![sw(0, 0, 0)],                     // over its own code
        vec![lui(T1, 0x400_0000), T1 << 15 | 0x67], // jump to nowhere
        vec![addi(A7, 0, 77), ECALL],          // unknown call
    ];
    for crash in crashes {
        let (report, paid) = claim(&echo(), &echo_but_on_42(&crash), &[42]);
        assert_eq!((report.verdict, paid), (Verdict::RewriteCrashed, true), "{crash:x?}");
    }
}

#[test]
fn a_rewrite_that_never_stops_is_paid() {
    let (report, paid) = claim(&echo(), &echo_but_on_42(&[jump(0)]), &[42]);
    assert_eq!((report.verdict, paid), (Verdict::RewriteTooSlow, true));
}

#[test]
fn a_rewrite_that_is_a_little_slower_is_not_paid() {
    // 1,000 turns of a loop of 2 instructions: far above 4 times the 15 steps of the echo, but far
    // below the minimum every rewrite may use.
    let slower = echo_but_on_42(&[addi(T1, 0, 1000), addi(T1, T1, -1), bne(T1, 0, -1)]);
    let (report, paid) = claim(&echo(), &slower, &[42]);
    assert_eq!((report.verdict, paid), (Verdict::Same, false));
    assert!(report.rewrite.steps > 100 * report.original.steps);
}

#[test]
fn a_rewrite_cannot_hide_behind_out_of_scope() {
    let rewrite = echo_but_on_42(&ask(call::OUT_OF_SCOPE));
    let (report, paid) = claim(&echo(), &rewrite, &[42]);
    assert_eq!((report.verdict, paid), (Verdict::RewriteCrashed, true));
}

#[test]
fn a_rewrite_that_writes_too_much_is_paid() {
    // Writes 64 KiB, three times, from a memory of zeroes.
    let write = [lui(A0, 0x2000), lui(A1, 0x1_0000), addi(A7, 0, call::WRITE as i32), ECALL, ECALL, ECALL];
    let (report, paid) = claim(&echo(), &echo_but_on_42(&write), &[42]);
    assert_eq!((report.verdict, paid), (Verdict::DifferentOutput, true));
}

#[test]
fn running_out_of_memory_is_never_paid() {
    let heap = echo_but_on_42(&ask(call::OUT_OF_MEMORY));
    // Calls itself forever, pushing 16 bytes each time.
    let stack = echo_but_on_42(&[addi(SP, SP, -16), sw(0, SP, 0), jump(-2)]);
    for full in [heap, stack] {
        let (report, paid) = claim(&echo(), &full, &[42]);
        assert_eq!((report.verdict, paid), (Verdict::RewriteOutOfMemory, false));
        let (report, paid) = claim(&full, &echo(), &[42]);
        assert_eq!((report.verdict, paid), (Verdict::OriginalOutOfMemory, false));
    }
}

/// The dodge that the memory clause is for: not knowing the answer, and running out of memory instead.
#[test]
fn with_a_memory_clause_running_out_of_memory_is_paid() {
    let dodge = echo_but_on_42(&ask(call::OUT_OF_MEMORY));
    let (report, paid) = claim_with_clause(4, &echo(), &dodge, &[42]);
    assert_eq!((report.verdict, paid), (Verdict::RewriteTooHungry, true));
    // The original may run out of memory: then it does not say what is right.
    let (report, paid) = claim_with_clause(4, &dodge, &echo(), &[42]);
    assert_eq!((report.verdict, paid), (Verdict::OriginalOutOfMemory, false));
}

#[test]
fn a_memory_clause_counts_what_is_written() {
    let uses = |pages| echo_but_on_42(&fill(pages));
    // Both write one more page, for the byte they read.
    let cases = [
        // Below the minimum, the original does not matter.
        (1, 4, MINIMUM_MEMORY - 4, Verdict::Same),
        (1, 4, MINIMUM_MEMORY, Verdict::RewriteTooHungry),
        (0, 4, MINIMUM_MEMORY, Verdict::Same),
        (4, 200, 800, Verdict::Same),
        (4, 200, 804, Verdict::RewriteTooHungry),
        // A greedy original costs its rewrite nothing.
        (4, 804, 200, Verdict::Same),
    ];
    for (factor, original, rewrite, expected) in cases {
        let (report, paid) = claim_with_clause(factor, &uses(original), &uses(rewrite), &[42]);
        assert_eq!((report.verdict, paid), (expected, expected != Verdict::Same), "{factor} {original} {rewrite}");
        assert_eq!((report.original.pages, report.rewrite.pages), (original + 1, rewrite + 1));
    }
}

/// Where the rewrite is allowed more than there is, running out of it proves nothing.
#[test]
fn a_memory_clause_asks_for_nothing_impossible() {
    let original = echo_but_on_42(&fill(RAM_PAGES as u32 / 4));
    let (report, paid) = claim_with_clause(4, &original, &echo_but_on_42(&ask(call::OUT_OF_MEMORY)), &[42]);
    assert_eq!((report.verdict, paid), (Verdict::RewriteOutOfMemory, false));
}

/// A wrong answer stays a wrong answer, however much memory it took.
#[test]
fn a_memory_clause_does_not_hide_a_wrong_answer() {
    let mut wrong = fill(804).to_vec();
    wrong.push(addi(T0, 0, 43));
    let (report, _) = claim_with_clause(4, &echo(), &echo_but_on_42(&wrong), &[42]);
    assert_eq!(report.verdict, Verdict::DifferentOutput);
}

#[test]
fn nothing_is_paid_when_the_original_does_not_answer() {
    let cases = [
        (vec![EBREAK], Verdict::OriginalCrashed),
        (vec![sw(0, 0, 0)], Verdict::OriginalCrashed),
        (ask(call::OUT_OF_SCOPE).to_vec(), Verdict::OutOfScope),
    ];
    for (then, expected) in cases {
        let (report, paid) = claim(&echo_but_on_42(&then), &echo(), &[42]);
        assert_eq!((report.verdict, paid), (expected, false));
        assert_eq!(report.rewrite.steps, 0, "the rewrite must not even run");
    }
}

#[test]
fn an_original_longer_than_agreed_gives_no_verdict() {
    let world = World::new();
    let mut terms = world.terms(&echo_but_on_42(&[jump(0)]), &echo());
    terms.max_steps = 10_000;
    let pact = world.propose(&terms);
    world.contract.accept(&pact);
    world.commit(pact, &world.hunter, &[42]);
    world.wait(DELAY);
    let report = world.contract.reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&[42]));
    assert_eq!((report.verdict, report.difference), (Verdict::OriginalTooLong, false));
}

#[test]
fn a_duel_too_long_for_one_transaction_changes_nothing() {
    let world = World::new();
    let pact = world.open(&echo_but_on_42(&[jump(0)]), &echo());
    world.commit(pact, &world.hunter, &[42]);
    world.wait(DELAY);
    for _ in 0..2 {
        // Asking twice gives the same answer: the commitment has not been used up.
        let refusal =
            world.contract.try_reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&[42]));
        assert_eq!(refusal, Err(Ok(Error::NeedsTrial)));
    }
}
