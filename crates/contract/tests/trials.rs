//! Duels spread over several transactions: same rulings, no way to jump the queue, no way to block it.

mod common;

use common::{
    asm::*, built, echo_but_on_42, echo_with, fill, input, program, program_with_data, World, AMOUNT, DATA,
    DEADLINE, DELAY, WINDOW,
};
use faux_jumeaux::{Error, Report, Stage, Status, Verdict, REVEAL_GRACE};
use faux_jumeaux_machine::call;
use soroban_sdk::testutils::{Address as _, MockAuth, MockAuthInvoke};
use soroban_sdk::{Address, IntoVal, Symbol};

const REWARD: i128 = AMOUNT * 6 / 10;

macro_rules! refused {
    ($call:expr) => {
        $call.err().expect("should have been refused").expect("should have been a named error")
    };
}

fn echo() -> Vec<u8> {
    echo_with(&[])
}

fn wrong_on_42() -> Vec<u8> {
    echo_but_on_42(&[addi(T0, 0, 43)])
}

fn exit_with(code: i32) -> Vec<u8> {
    program(&[addi(A0, 0, code), addi(A7, 0, call::EXIT as i32), ECALL])
}

fn open_trial(world: &World, pact: u64, hunter: &Address, input: &[u8]) -> u32 {
    world.commit(pact, hunter, input);
    world.wait(DELAY);
    world.contract.trial_open(&pact, hunter, &world.salt(), &world.bytes(input))
}

/// Advances a trial to its end, `slice()` steps at a time.
fn finish(world: &World, pact: u64, trial: u32, mut slice: impl FnMut() -> u32) -> (Report, u32) {
    for transactions in 1.. {
        if let Stage::Ruled(report) = world.contract.trial_step(&pact, &trial, &slice()).stage {
            return (report, transactions);
        }
    }
    unreachable!()
}

/// Numbers between 0 and `largest`, always the same ones.
fn slices(largest: u32) -> impl FnMut() -> u32 {
    let mut seed = 1u32;
    move || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 8) % (largest + 1)
    }
}

/// Checks that a trial says exactly what a duel in one transaction says.
fn same_as_in_one_go(original: &[u8], rewrite: &[u8], input: &[u8], largest: u32, expected: Verdict) {
    same_with_clause(0, original, rewrite, input, largest, expected);
}

fn same_with_clause(factor: u32, original: &[u8], rewrite: &[u8], input: &[u8], largest: u32, expected: Verdict) {
    let world = World::new();
    world.env.cost_estimate().disable_resource_limits();
    world.env.cost_estimate().budget().reset_unlimited();
    let mut terms = world.terms(original, rewrite);
    (terms.max_steps, terms.memory_factor) = (1_000_000, factor);
    let pact = world.propose(&terms);
    world.contract.accept(&pact);
    let whole =
        world.contract.duel(&terms.original, &terms.rewrite, &world.bytes(input), &terms.max_steps, &terms.memory_factor);
    assert_eq!(whole.verdict, expected);

    let trial = open_trial(&world, pact, &world.hunter, input);
    let (report, transactions) = finish(&world, pact, trial, slices(largest));
    assert_eq!(report, whole, "cut in {transactions}");
    let paid = world.contract.pact(&pact).status == Status::Paid;
    assert_eq!(paid, report.difference);
    assert_eq!(world.token.balance(&world.hunter), if paid { REWARD } else { 0 });
}

#[test]
fn every_verdict_survives_being_cut() {
    let ask = |number: u32| [addi(A7, 0, number as i32), ECALL];
    let forever = [jump(0)];
    // Writes the same page over and over.
    let chatter = [lui(A0, 0x1000), lui(A1, 0x1000), addi(A7, 0, call::WRITE as i32), ECALL, jump(-4)];
    let cases: &[(Vec<u8>, Vec<u8>, Verdict)] = &[
        (echo(), echo_with(&[addi(0, 0, 0)]), Verdict::Same),
        (echo(), wrong_on_42(), Verdict::DifferentOutput),
        (echo(), echo_but_on_42(&chatter), Verdict::DifferentOutput),
        // Only the exit code changes.
        (exit_with(1), exit_with(2), Verdict::DifferentOutput),
        (echo(), echo_but_on_42(&[EBREAK]), Verdict::RewriteCrashed),
        (echo(), echo_but_on_42(&forever), Verdict::RewriteTooSlow),
        (echo(), echo_but_on_42(&ask(call::OUT_OF_MEMORY)), Verdict::RewriteOutOfMemory),
        (echo_but_on_42(&[EBREAK]), echo(), Verdict::OriginalCrashed),
        (echo_but_on_42(&ask(call::OUT_OF_SCOPE)), echo(), Verdict::OutOfScope),
        (echo_but_on_42(&ask(call::OUT_OF_MEMORY)), echo(), Verdict::OriginalOutOfMemory),
        (echo_but_on_42(&chatter), echo(), Verdict::OriginalTooLong),
    ];
    for (original, rewrite, expected) in cases {
        let largest = if *expected == Verdict::RewriteTooSlow { 3_000 } else { 5 };
        same_as_in_one_go(original, rewrite, &[42], largest, *expected);
    }
    let endless = echo_but_on_42(&forever);
    same_as_in_one_go(&endless, &echo(), &[42], 200_000, Verdict::OriginalTooLong);
}

/// The pages written before a cut still count after it.
#[test]
fn a_memory_clause_survives_being_cut() {
    let uses = |pages| echo_but_on_42(&fill(pages));
    let dodge = echo_but_on_42(&[addi(A7, 0, call::OUT_OF_MEMORY as i32), ECALL]);
    same_with_clause(4, &uses(200), &uses(800), &[42], 500, Verdict::Same);
    same_with_clause(4, &uses(200), &uses(804), &[42], 500, Verdict::RewriteTooHungry);
    same_with_clause(4, &echo(), &dodge, &[42], 5, Verdict::RewriteTooHungry);
}

#[test]
fn real_programs_survive_being_cut() {
    let (original, published, fixed) = (built("gif-original"), built("gif-published"), built("gif-fixed"));
    let odd = input("strange-version.gif");
    same_as_in_one_go(&original, &published, &odd, 2_000, Verdict::DifferentOutput);
    same_as_in_one_go(&original, &fixed, &odd, 2_000, Verdict::Same);
    same_as_in_one_go(&original, &published, &input("treescap.gif"), 20_000, Verdict::Same);
}

/// Compares programs whose memory and output are easy to lose between two transactions.
fn cut_everywhere(code: &[u32], data: &[u8], expected_output: &[u8]) {
    let with = |padding: &[u32]| {
        let mut all = padding.to_vec();
        all.extend(code);
        all.extend([addi(A0, 0, 0), addi(A7, 0, call::EXIT as i32), ECALL]);
        program_with_data(&all, data)
    };
    let (original, rewrite) = (with(&[]), with(&[addi(0, 0, 0)]));
    same_as_in_one_go(&original, &rewrite, &[], 0, Verdict::Same);
    let world = World::new();
    let program = world.publish(&original);
    let report = world.contract.duel(&program, &program, &world.bytes(&[]), &1_000, &0);
    let expected = world.env.crypto().sha256(&world.bytes(expected_output)).to_bytes();
    assert_eq!(report.original.output, expected);
}

/// Goes nowhere, but gives a chance to cut.
const CUT: u32 = 0x0040_006f;

/// Writes the four bytes at an address to the output.
fn show(address: u32) -> [u32; 4] {
    [lui(A0, address), addi(A1, 0, 4), addi(A7, 0, call::WRITE as i32), ECALL]
}

/// Large buffers filled with zeroes, as `calloc` makes them, are not worth paying for.
#[test]
fn blank_pages_are_not_stored() {
    let world = World::new();
    let spin = [lui(T2, 0x1_0000), addi(T2, T2, -1), bne(T2, 0, -1)];
    let mut body = vec![lui(T1, 0x8000), sw(0, T1, 0), sw(T1, T1, 1024)];
    body.extend(spin);
    let pact = world.open(&echo_with(&body), &echo());
    let trial = open_trial(&world, pact, &world.hunter, &[42]);
    world.contract.trial_step(&pact, &trial, &1_000);
    let is_stored = |page: u32| {
        let key = (Symbol::new(&world.env, "TrialPage"), pact, trial, page);
        world.env.as_contract(&world.contract.address, || world.env.storage().temporary().has(&key))
    };
    assert_eq!([32, 33, 34].map(is_stored), [false, true, false]);
}

/// Nor are they missed, where the program started with something else.
#[test]
fn data_erased_by_the_program_stays_erased() {
    let mut code = vec![lui(T1, DATA), sw(0, T1, 0), CUT, CUT];
    code.extend(show(DATA));
    cut_everywhere(&code, &[1, 2, 3, 4], &[0; 4]);
}

/// Or where something else was stored before.
#[test]
fn memory_erased_later_stays_erased() {
    // Pages 32, 36 and 60: the set of pages has 8 of them in each byte.
    for far in [0x8000, 0x9000, 0xf000] {
        let mut code = vec![lui(T1, far), addi(T0, 0, 7), sw(T0, T1, 0), CUT, CUT, sw(0, T1, 0), CUT, CUT];
        code.extend(show(far));
        cut_everywhere(&code, &[], &[0; 4]);
    }
}

#[test]
fn an_output_written_little_by_little_is_whole() {
    let mut code = vec![];
    for _ in 0..3 {
        code.extend(show(DATA));
        code.push(CUT);
    }
    cut_everywhere(&code, &[1, 2, 3, 4], &[1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 3, 4]);
}

#[test]
fn a_copycat_cannot_overtake_the_first_hunter() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let first = open_trial(&world, pact, &world.hunter, &[42]);

    // The input is now public. Somebody else uses it, and is faster.
    let copycat = Address::generate(&world.env);
    let second = open_trial(&world, pact, &copycat, &[42]);
    world.contract.trial_step(&pact, &second, &1_000);
    let (report, _) = finish(&world, pact, second, || 1_000);
    assert!(report.difference);
    assert_eq!(world.token.balance(&copycat), 0);
    assert!(matches!(world.contract.pact(&pact).status, Status::Found(winner) if winner.hunter == copycat));
    assert_eq!(refused!(world.contract.try_settle(&pact)), Error::TooEarlyToSettle);

    finish(&world, pact, first, || 1_000);
    assert_eq!(world.contract.pact(&pact).status, Status::Paid);
    assert_eq!(world.balances(), [9 * AMOUNT + AMOUNT - REWARD, 0, REWARD, 0]);
    assert_eq!(world.token.balance(&copycat), 0);
}

#[test]
fn a_single_transaction_claim_waits_for_earlier_trials_too() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let first = open_trial(&world, pact, &world.hunter, &[42]);
    let copycat = Address::generate(&world.env);
    world.commit(pact, &copycat, &[42]);
    world.wait(DELAY);
    let report = world.contract.reveal(&pact, &copycat, &world.salt(), &world.bytes(&[42]));
    assert!(report.difference);
    assert_eq!(world.token.balance(&copycat), 0);
    finish(&world, pact, first, || 1_000);
    assert_eq!(world.token.balance(&world.hunter), REWARD);
}

#[test]
fn a_winner_is_paid_as_soon_as_the_earlier_trials_failed() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let slow = Address::generate(&world.env);
    let first = open_trial(&world, pact, &slow, &[7]);
    let second = open_trial(&world, pact, &world.hunter, &[42]);
    finish(&world, pact, second, || 1_000);
    assert_eq!(world.token.balance(&world.hunter), 0);
    let (report, _) = finish(&world, pact, first, || 1_000);
    assert_eq!(report.verdict, Verdict::Same);
    assert_eq!(world.token.balance(&world.hunter), REWARD);
    assert_eq!(world.contract.pact(&pact).status, Status::Paid);
}

#[test]
fn a_trial_left_unfinished_cannot_block_the_money() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let nuisance = Address::generate(&world.env);
    open_trial(&world, pact, &nuisance, &[1]);
    let abandoned_at = world.env.ledger().sequence();
    let second = open_trial(&world, pact, &world.hunter, &[42]);
    // Opened after the winner's: changes nothing to the wait.
    let third = open_trial(&world, pact, &nuisance, &[2]);
    finish(&world, pact, second, || 1_000);

    // Nothing new starts while a winner waits.
    let commitment = world.commitment(pact, &nuisance, &[3]);
    assert_eq!(refused!(world.contract.try_commit(&pact, &commitment)), Error::DifferenceFound);
    assert_eq!(refused!(world.contract.try_trial_step(&pact, &third, &1)), Error::DifferenceFound);
    assert_eq!(refused!(world.contract.try_release(&pact)), Error::DifferenceFound);

    world.wait(abandoned_at + WINDOW - world.env.ledger().sequence());
    assert_eq!(refused!(world.contract.try_settle(&pact)), Error::TooEarlyToSettle);
    world.wait(1);
    world.contract.settle(&pact);
    assert_eq!(world.token.balance(&world.hunter), REWARD);
    assert_eq!(refused!(world.contract.try_settle(&pact)), Error::AlreadyPaid);
}

#[test]
fn a_trial_may_end_at_its_last_ledger() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let trial = open_trial(&world, pact, &world.hunter, &[42]);
    world.wait(WINDOW);
    finish(&world, pact, trial, || 1_000);
    assert_eq!(world.token.balance(&world.hunter), REWARD);
}

#[test]
fn a_trial_opened_at_the_last_moment_delays_the_author_but_not_for_ever() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    assert_eq!(refused!(world.contract.try_settle(&pact)), Error::NothingToSettle);
    let last = DEADLINE + DELAY + REVEAL_GRACE;
    world.wait(DEADLINE - world.env.ledger().sequence());
    world.commit(pact, &world.hunter, &[42]);
    world.wait(last - DEADLINE);
    let trial =
        world.contract.trial_open(&pact, &world.hunter, &world.salt(), &world.bytes(&[42]));
    world.wait(WINDOW);
    assert_eq!(refused!(world.contract.try_release(&pact)), Error::TooEarlyToRelease);
    world.wait(1);
    assert_eq!(refused!(world.contract.try_trial_step(&pact, &trial, &1_000)), Error::TrialExpired);
    world.contract.release(&pact);
    assert_eq!(world.token.balance(&world.author), AMOUNT);
}

#[test]
fn only_the_hunter_can_move_a_trial() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let trial = open_trial(&world, pact, &world.hunter, &[42]);
    let stranger = Address::generate(&world.env);
    let args = (pact, trial, 0u32).into_val(&world.env);
    let invoke = MockAuthInvoke {
        contract: &world.contract.address,
        fn_name: "trial_step",
        args,
        sub_invokes: &[],
    };
    world.env.mock_auths(&[MockAuth { address: &stranger, invoke: &invoke }]);
    assert!(world.contract.try_trial_step(&pact, &trial, &0).is_err());
    world.env.mock_auths(&[MockAuth { address: &world.hunter, invoke: &invoke }]);
    assert!(world.contract.try_trial_step(&pact, &trial, &0).is_ok());
}

#[test]
fn trials_are_refused_by_name() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    assert_eq!(refused!(world.contract.try_trial_step(&pact, &1, &1)), Error::TrialNotFound);
    assert_eq!(refused!(world.contract.try_trial(&pact, &1)), Error::TrialNotFound);
    let (salt, bytes) = (world.salt(), world.bytes(&[42]));
    let open = || world.contract.try_trial_open(&pact, &world.hunter, &salt, &bytes);
    assert_eq!(refused!(open()), Error::NoSuchCommitment);
    let trial = open_trial(&world, pact, &world.hunter, &[7]);
    finish(&world, pact, trial, || 1_000);
    assert_eq!(refused!(world.contract.try_trial_step(&pact, &trial, &1)), Error::TrialOver);
    // A commitment opens one trial only.
    let reuse = world.contract.try_trial_open(&pact, &world.hunter, &salt, &world.bytes(&[7]));
    assert_eq!(refused!(reuse), Error::NoSuchCommitment);
}

/// The worst that can happen to a trial is to lose a piece of its memory. It must never be judged
/// without it.
#[test]
fn a_lost_page_never_becomes_a_verdict() {
    let bytes = input("strange-version.gif");
    for name in ["TrialPage", "TrialRun", "TrialInput"] {
        let world = World::new();
        world.env.cost_estimate().disable_resource_limits();
        world.env.cost_estimate().budget().reset_unlimited();
        let pact = world.open(&built("gif-original"), &built("gif-fixed"));
        let trial = open_trial(&world, pact, &world.hunter, &bytes);
        let stage = world.contract.trial_step(&pact, &trial, &20_000).stage;
        assert!(matches!(stage, Stage::Original(_)));

        let env = &world.env;
        let lost = env.as_contract(&world.contract.address, || {
            let storage = env.storage().temporary();
            let name = Symbol::new(env, name);
            let side = (Symbol::new(env, "Original"),);
            let lose = |key: soroban_sdk::Val| {
                let found = storage.has(&key);
                storage.remove(&key);
                found
            };
            lose((name.clone(), pact, trial).into_val(env))
                || lose((name.clone(), pact, trial, side.clone()).into_val(env))
                || lose((name.clone(), pact, trial, side, 0u32).into_val(env))
                || (0..2048u32).any(|page| lose((name.clone(), pact, trial, page).into_val(env)))
        });
        assert!(lost, "nothing was stored under {name}");
        let step = world.contract.try_trial_step(&pact, &trial, &1_000_000);
        assert_eq!(refused!(step), Error::TrialExpired, "{name}");
    }
}
