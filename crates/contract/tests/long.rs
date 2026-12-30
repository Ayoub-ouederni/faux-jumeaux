//! Long claims: an honest one is paid, and no false one survives somebody who looks.

mod common;

use common::{asm::*, claims::*, echo_but_on_42, echo_with, fill, program, World, AMOUNT, DELAY, WINDOW};
use faux_jumeaux::{
    Error, LongStage, Status, Terms, Verdict, DAY, MIN_CONTEST_WINDOW, REVEAL_GRACE, SETTLE_GRACE,
};
use faux_jumeaux_machine::slice::{CHECKPOINT_LEN, SLICE_PAGES};
use faux_jumeaux_machine::{call, Stop, HEADER_LEN, MAX_OUTPUT};
use soroban_sdk::testutils::{Address as _, MockAuth, MockAuthInvoke};
use soroban_sdk::{Address, BytesN, IntoVal};

const REWARD: i128 = AMOUNT * 6 / 10;

macro_rules! refused {
    ($call:expr) => {
        $call.err().expect("should have been refused").expect("should have been a named error")
    };
}

/// Reads a byte, counts to about 1.6 million for each unit of it, touching memory, and writes `answer`.
fn counter(answer: i32) -> Vec<u8> {
    let (s0, s1) = (8, 9);
    program(&[
        // read(0x3000, 1)
        lui(A0, 0x3000), addi(A1, 0, 1), addi(A7, 0, call::READ as i32), ECALL,
        lui(T0, 0x3000), lbu(s0, T0, 0),
        // each unit: 400,000 rounds of four steps
        lui(s1, 0x6_2000), addi(s1, s1, -1_408),
        sw(s1, SP, -4), addi(0, 0, 0), addi(s1, s1, -1), bne(s1, 0, -3),
        addi(s0, s0, -1), bne(s0, 0, -7),
        // write(answer)
        addi(T1, 0, answer), sw(T1, T0, 0), lui(A0, 0x3000), addi(A1, 0, 4), addi(A7, 0, call::WRITE as i32), ECALL,
        addi(A0, 0, 0), addi(A7, 0, call::EXIT as i32), ECALL,
    ])
}

/// The answers differ, after about 3.2 million steps each.
fn different() -> Case {
    Case::new(World::new(), counter(1), counter(2), &[2])
}

/// They do not.
fn same() -> Case {
    // Another program, with the same answer.
    let mut rewrite = counter(1);
    rewrite.extend(EBREAK.to_le_bytes());
    let code_len = (rewrite.len() - HEADER_LEN) as u32;
    rewrite[4..8].copy_from_slice(&code_len.to_le_bytes());
    Case::new(World::new(), counter(1), rewrite, &[2])
}

#[test]
fn an_honest_claim_is_paid_once_the_time_to_contest_has_passed() {
    let case = different();
    let World { contract, hunter, client, .. } = &case.world;
    let before = case.balance(client);
    let runs = case.runs();
    assert!(runs[0].list.len() > 3);
    let claim = case.claim(&runs);
    assert_eq!(case.balance(hunter), 0, "the bond was taken");
    assert_eq!(refused!(contract.try_long_settle(&case.pact, &claim)), Error::TooEarlyToSettle);
    assert_eq!(refused!(contract.try_release(&case.pact)), Error::TooEarlyToRelease);

    let LongStage::Answered(report, _) = case.stage(claim) else { panic!() };
    assert_eq!(report.verdict, Verdict::DifferentOutput);
    assert_eq!(report.original.steps, runs[0].ending.checkpoint.state.steps);
    assert_eq!((report.original.output_len, report.original.exit_code), (4, 0));

    case.wait_for_the_end();
    contract.long_settle(&case.pact, &claim);
    assert_eq!(case.balance(hunter), BOND + REWARD);
    assert_eq!(case.balance(client), before + AMOUNT - REWARD);
    assert_eq!(contract.pact(&case.pact).status, Status::Paid);
    assert_eq!(case.stage(claim), LongStage::Upheld(report));
    assert_eq!(case.balance(&contract.address), 0);
    assert_eq!(refused!(contract.try_long_settle(&case.pact, &claim)), Error::WrongStage);
}

#[test]
fn an_honest_list_survives_a_contest_of_every_slice() {
    let case = different();
    let runs = case.runs();
    let claim = case.claim(&runs);
    let until = case.stage(claim);
    let challenger = Address::generate(&case.world.env);
    let slices = runs[0].list.len() + runs[1].list.len();
    for slice in 0..slices {
        assert!(!case.contest(claim, &challenger, slice, runs[0].list.len()), "slice {slice}");
    }
    assert_eq!(case.stage(claim), until, "a contest that fails changes nothing");
    assert_eq!(case.balance(&challenger), 0);
}

/// Every way to be wrong about one slice, in both runs.
/// The further apart its pages are, the more fingerprints it takes to show them.
#[test]
fn a_slice_can_use_pages_all_over_the_memory() {
    // A page out of 8, 90 times.
    let mut everywhere = vec![lui(T1, 0x10_0000), addi(T2, 0, 90), sw(T1, T1, 0)];
    everywhere.extend([addi(T1, T1, 1_024); 8]);
    everywhere.extend([addi(T2, T2, -1), bne(T2, 0, -10)]);
    let case = Case::new(World::new(), echo_with(&everywhere), echo_but_on_42(&[addi(T0, 0, 43)]), &[42]);
    let runs = case.runs();
    let originals = runs[0].list.len();
    let claim = case.claim(&runs);
    let proof = prove(&case.files[0], &case.input, 0);
    assert!(proof.len() > 90 * 3 * 32, "three fingerprints a page, and the pages themselves are blank");
    let doubter = Address::generate(&case.world.env);
    for slice in 0..originals {
        assert!(!case.contest(claim, &doubter, slice, originals));
    }
}

/// The machine ends a slice when it has used as many pages as a proof may show. That one can be shown.
#[test]
fn a_slice_that_uses_the_most_pages_can_be_replayed() {
    let case = Case::new(World::new(), echo_with(&fill(200)), echo_but_on_42(&[addi(T0, 0, 43)]), &[42]);
    let runs = case.runs();
    assert_eq!(runs[0].list.len(), 3, "200 pages, 96 at a time");
    let claim = case.claim(&runs);
    let shown = prove(&case.files[0], &case.input, 0);
    assert_eq!(shown[CHECKPOINT_LEN..][..2], (SLICE_PAGES as u16).to_le_bytes());
    let doubter = Address::generate(&case.world.env);
    for slice in 0..4 {
        assert!(!case.contest(claim, &doubter, slice, 3), "slice {slice}");
    }
}

#[test]
fn a_false_slice_costs_the_bond_wherever_it_is() {
    let slices = same().runs()[0].list.len();
    for (side, slice) in [(0, 0), (0, 2), (1, 0), (1, 1)] {
        let case = same();
        let mut runs = case.runs();
        // The liar goes on from an invented fingerprint, up to an answer of their own.
        for (i, hash) in runs[side].list.iter_mut().enumerate().skip(slice) {
            *hash = [i as u8; 32];
        }
        runs[side].ending.checkpoint.state.registers[10] = 1;
        *runs[side].list.last_mut().unwrap() = runs[side].ending.hash(&Sha);
        let claim = case.claim(&runs);

        let World { contract, author, hunter, env, .. } = &case.world;
        let challenger = Address::generate(env);
        let at = side * slices + slice;
        assert!(case.contest(claim, &challenger, at, slices));
        assert_eq!(case.stage(claim), LongStage::Refuted(at as u32));
        assert_eq!([&challenger, author, hunter].map(|who| case.balance(who)), [BOND / 2, 0, 0]);
        // The pact goes on as if nothing had happened.
        case.wait_for_the_end();
        assert_eq!(refused!(contract.try_long_settle(&case.pact, &claim)), Error::WrongStage);
        assert_eq!(contract.pact(&case.pact).status, Status::Open);
        assert_eq!(contract.pact(&case.pact).trials.running, 0);
        assert_eq!(contract.pact(&case.pact).forfeited, BOND / 2, "for whoever gets the money in the end");
        assert_eq!(case.balance(&contract.address), AMOUNT + BOND / 2);
    }
}

#[test]
fn a_run_cannot_be_said_to_end_early_late_or_differently() {
    // Too early: the last slice of the rewrite is "forgotten", and what is shown is not an end.
    let case = different();
    let mut runs = case.runs();
    runs[1] = run(&case.files[1], &case.input, runs[1].list.len() - 1);
    let claim = case.open([runs[0].list.len(), runs[1].list.len()]);
    case.send_list(claim, &runs);
    let bytes = |run: &Run| case.world.bytes(&run.ending.to_bytes());
    let answer = |a: &Run, b: &Run| refused!(case.world.contract.try_long_answer(&case.pact, &claim, &bytes(a), &bytes(b)));
    assert_eq!(answer(&runs[0], &runs[1]), Error::RunNotFinished);
    // Another end than the one in the list.
    let mut other = runs[1].clone();
    other.ending.checkpoint.stop = Stop::BadAccess;
    assert_eq!(answer(&runs[0], &other), Error::WrongEnding);
    assert_eq!(answer(&runs[1], &runs[0]), Error::WrongEnding);

    // The same lie, with a list that agrees with it: "the rewrite crashed there".
    let case = same();
    let mut runs = case.runs();
    let slices = runs[0].list.len();
    runs[1] = run(&case.files[1], &case.input, 2);
    runs[1].ending.checkpoint.stop = Stop::BadAccess;
    runs[1].list[1] = runs[1].ending.hash(&Sha);
    let claim = case.claim(&runs);
    assert!(matches!(case.stage(claim), LongStage::Answered(report, _) if report.verdict == Verdict::RewriteCrashed));
    assert!(case.contest(claim, &case.world.author, slices + 1, slices));
    assert_eq!(case.balance(&case.world.author), BOND / 2);

    // Too late: slices after the end can only repeat it. Anything else is false.
    let case = same();
    let mut runs = case.runs();
    runs[1].ending.checkpoint.state.registers[10] = 9;
    let invented = runs[1].ending.hash(&Sha);
    runs[1].list.push(invented);
    let claim = case.claim(&runs);
    assert!(!case.contest(claim, &case.world.author, 2 * slices - 1, slices));
    assert!(case.contest(claim, &case.world.author, 2 * slices, slices));
}

#[test]
fn a_contest_that_hides_something_is_refused_and_changes_nothing() {
    let case = different();
    let runs = case.runs();
    let claim = case.claim(&runs);
    let challenger = Address::generate(&case.world.env);
    let honest = prove(&case.files[0], &case.input, 1);
    let contest = |proof: &[u8]| {
        case.contest_with(claim, &challenger, 1, proof)
    };
    // Only one page is used here, the stack. Show the last page of memory instead.
    let mut hidden = honest.clone();
    let count_at = CHECKPOINT_LEN;
    assert_eq!(hidden[count_at..count_at + 2], [1, 0]);
    let idle = {
        // A program that uses no memory at all proves its slices with the last page.
        let idle = program(&[addi(0, 0, 0), jump(-1)]);
        prove(&idle, &[], 0)
    };
    hidden.truncate(count_at + 2);
    hidden.extend(&idle[count_at + 2..]);
    assert_eq!(contest(&hidden), Err(Error::PageMissing));

    let mut altered = honest.clone();
    altered[8] ^= 1;
    assert_eq!(contest(&altered), Err(Error::WrongStart));
    for length in [0, 100, CHECKPOINT_LEN + 1, CHECKPOINT_LEN + 3, honest.len() - 1, honest.len() - 32] {
        assert_eq!(contest(&honest[..length]), Err(Error::BadProof), "{length} bytes");
    }
    // A run with a full output is possible, but not this one. A fuller one is not.
    let with_output = |length: usize| {
        let mut proof = honest.clone();
        proof[4 * 34..][..4].copy_from_slice(&(length as u32).to_le_bytes());
        contest(&proof)
    };
    assert_eq!(with_output(MAX_OUTPUT), Err(Error::WrongStart));
    assert_eq!(with_output(MAX_OUTPUT + 1), Err(Error::BadProof));
    assert_eq!(with_output(u32::MAX as usize), Err(Error::BadProof));
    // Proof of another slice.
    assert_eq!(contest(&prove(&case.files[0], &case.input, 2)), Err(Error::WrongStart));
    assert!(matches!(case.stage(claim), LongStage::Answered(..)));
    assert_eq!(contest(&honest), Ok(false));
}

#[test]
fn contesting_oneself_does_not_save_the_bond() {
    // The author lies from another account, then contests the lie before anybody else does.
    let case = different();
    let World { contract, author, hunter, .. } = &case.world;
    let (lie, last) = lie_about_the_original(&case);
    let claim = case.claim(&lie);
    assert!(case.contest(claim, author, last, lie[0].list.len()));
    assert_eq!([author, hunter].map(|who| case.balance(who)), [BOND / 2, 0]);
    // The other half is for the finder who comes later, and was the reason to lie.
    let finder = wins_a_trial(&case, claim + 1);
    assert_eq!([author, &finder].map(|who| case.balance(who)), [BOND / 2, REWARD + BOND / 2]);
    assert_eq!(case.balance(&contract.address), 0);
}

/// Once the money of the pact is gone, there is nothing left to add half a bond to.
#[test]
fn a_lie_that_comes_after_the_winner_changes_nothing_for_them() {
    let case = different();
    let World { contract, author, hunter, env, .. } = &case.world;
    // The finder announces first. The liar opens a claim in the meantime, after the trial of the finder.
    let finder = Address::generate(env);
    case.world.commit(case.pact, &finder, &[1]);
    case.world.wait(DELAY);
    let trial = contract.trial_open(&case.pact, &finder, &case.world.salt(), &case.world.bytes(&[1]));
    let (lie, last) = lie_about_the_original(&case);
    let claim = case.claim(&lie);
    rule(&case, trial);
    assert_eq!((contract.pact(&case.pact).status, case.balance(&finder)), (Status::Paid, REWARD));

    let challenger = Address::generate(env);
    assert!(case.contest(claim, &challenger, last, lie[0].list.len()));
    assert_eq!([&challenger, author, hunter].map(|who| case.balance(who)), [BOND / 2, BOND / 2, 0]);
    assert_eq!((contract.pact(&case.pact).forfeited, case.balance(&contract.address)), (0, 0));
}

/// Somebody who has worked out nothing announces a contest of the right slice, waits for an honest proof,
/// and tries to be faster with a copy of it.
#[test]
fn a_proof_cannot_be_copied_even_by_who_has_announced_a_contest() {
    let case = different();
    let World { contract, env, .. } = &case.world;
    let (lie, last) = lie_about_the_original(&case);
    let claim = case.claim(&lie);
    let (honest, copycat) = (Address::generate(env), Address::generate(env));
    let (proof, salt, slice) = (prove(&case.files[0], &case.input, last), case.world.salt(), last as u32);
    case.announce(claim, &copycat, slice, &salt, &[]);
    case.announce(claim, &honest, slice, &salt, &proof);
    case.world.wait(DELAY);
    let show = |who: &Address| contract.try_contest(&case.pact, &claim, who, &salt, &slice, &case.world.bytes(&proof));
    assert_eq!(refused!(show(&copycat)), Error::NoSuchCommitment);
    assert_eq!(show(&honest), Ok(Ok(true)));
    assert_eq!([&honest, &copycat].map(|who| case.balance(who)), [BOND / 2, 0]);
}

#[test]
fn a_contest_cannot_be_copied_rushed_or_late() {
    let case = different();
    let World { contract, env, .. } = &case.world;
    let runs = case.runs();
    let claim = case.claim(&runs);
    let (first, copycat) = (Address::generate(env), Address::generate(env));
    let shown = prove(&case.files[0], &case.input, 0);
    let proof = case.world.bytes(&shown);
    let show = |who: &Address, slice: u32| {
        refused!(contract.try_contest(&case.pact, &claim, who, &case.world.salt(), &slice, &proof))
    };
    case.announce(claim, &first, 0, &case.world.salt(), &shown);
    assert_eq!(show(&first, 0), Error::RevealTooEarly);
    case.world.wait(DELAY);
    assert_eq!(show(&copycat, 0), Error::NoSuchCommitment);
    assert_eq!(show(&first, 1), Error::NoSuchCommitment);
    assert!(!contract.contest(&case.pact, &claim, &first, &case.world.salt(), &0, &proof));
    // Used up.
    assert_eq!(show(&first, 0), Error::NoSuchCommitment);

    // Announced at the last moment: still counts. Settling has to wait for it.
    case.world.wait(CONTEST - DELAY);
    case.announce(claim, &first, 0, &case.world.salt(), &shown);
    case.world.wait(1);
    let late = BytesN::from_array(env, &[1; 32]);
    assert_eq!(refused!(contract.try_contest_commit(&case.pact, &claim, &late)), Error::ContestTooLate);
    case.world.wait(DELAY + REVEAL_GRACE - 1);
    assert_eq!(refused!(contract.try_long_settle(&case.pact, &claim)), Error::TooEarlyToSettle);
    assert!(!contract.contest(&case.pact, &claim, &first, &case.world.salt(), &0, &proof));
    case.world.wait(1);
    contract.long_settle(&case.pact, &claim);
}

#[test]
fn lists_have_to_be_complete_well_made_and_in_time() {
    let case = different();
    let World { contract, hunter, .. } = &case.world;
    let runs = case.runs();
    let sizes = [runs[0].list.len(), runs[1].list.len()];
    case.world.give(hunter, 10 * BOND);
    case.world.commit(case.pact, hunter, &case.input);
    case.world.wait(DELAY);
    let try_open = |a: u32, b: u32| {
        refused!(contract.try_long_open(&case.pact, hunter, &case.world.salt(), &case.world.bytes(&case.input), &a, &b))
    };
    assert_eq!(try_open(0, 5), Error::BadSliceCount);
    assert_eq!(try_open(5, 0), Error::BadSliceCount);
    assert_eq!(try_open(16_384, 1), Error::BadSliceCount);
    assert_eq!(try_open(u32::MAX, u32::MAX), Error::BadSliceCount);

    let claim = contract.long_open(
        &case.pact, hunter, &case.world.salt(), &case.world.bytes(&case.input), &(sizes[0] as u32), &(sizes[1] as u32),
    );
    let endings = [0, 1].map(|side| case.world.bytes(&runs[side].ending.to_bytes()));
    let answer = || refused!(contract.try_long_answer(&case.pact, &claim, &endings[0], &endings[1]));
    assert_eq!(answer(), Error::ListIncomplete);
    for wrong in [vec![0; 32], vec![0; 32 * (sizes[0] + sizes[1]) + 1], vec![]] {
        assert_eq!(refused!(contract.try_long_list(&case.pact, &claim, &case.world.bytes(&wrong))), Error::BadList);
    }
    // The last ledger still counts.
    case.world.wait(WINDOW);
    case.send_list(claim, &runs);
    assert_eq!(refused!(contract.try_long_list(&case.pact, &claim, &case.world.bytes(&[]))), Error::BadList);
    case.world.wait(1);
    assert_eq!(answer(), Error::ListTooLate);
    // Anybody can now close it for the hunter.
    contract.long_withdraw(&case.pact, &claim);
    assert_eq!(case.stage(claim), LongStage::Withdrawn);
    assert_eq!(case.balance(hunter), 11 * BOND);
    assert_eq!(refused!(contract.try_long_withdraw(&case.pact, &claim)), Error::WrongStage);
    assert_eq!(refused!(contract.try_long_claim(&case.pact, &9)), Error::LongClaimNotFound);
}

#[test]
fn a_claim_without_a_difference_does_not_even_start() {
    let case = same();
    let runs = case.runs();
    let claim = case.open([runs[0].list.len(), runs[1].list.len()]);
    case.send_list(claim, &runs);
    let endings = [0, 1].map(|side| case.world.bytes(&runs[side].ending.to_bytes()));
    let World { contract, hunter, .. } = &case.world;
    assert_eq!(refused!(contract.try_long_answer(&case.pact, &claim, &endings[0], &endings[1])), Error::NoDifference);
    contract.long_withdraw(&case.pact, &claim);
    assert_eq!(case.balance(hunter), BOND);
}

/// Only the hunter may send the list, answer, or give up in time.
#[test]
fn nobody_can_speak_for_the_hunter() {
    let case = different();
    let World { contract, env, .. } = &case.world;
    let runs = case.runs();
    let claim = case.open([runs[0].list.len(), runs[1].list.len()]);
    let stranger = Address::generate(env);
    let nothing = case.world.bytes(&[]);
    macro_rules! as_stranger {
        ($method:ident, $name:literal, $($arg:expr),*) => {{
            let args = (case.pact, claim, $($arg),*).into_val(env);
            let invoke = MockAuthInvoke { contract: &contract.address, fn_name: $name, args, sub_invokes: &[] };
            contract.mock_auths(&[MockAuth { address: &stranger, invoke: &invoke }]).$method(&case.pact, &claim, $(&$arg),*).is_err()
        }};
    }
    assert!(as_stranger!(try_long_list, "long_list", nothing.clone()));
    assert!(as_stranger!(try_long_answer, "long_answer", nothing.clone(), nothing.clone()));
    let invoke = MockAuthInvoke { contract: &contract.address, fn_name: "long_withdraw", args: (case.pact, claim).into_val(env), sub_invokes: &[] };
    assert!(contract.mock_auths(&[MockAuth { address: &stranger, invoke: &invoke }]).try_long_withdraw(&case.pact, &claim).is_err());
}

/// Fingerprints are kept 1,024 at a time. Here the list needs two entries, and most of it is invented.
#[test]
fn a_list_may_be_long() {
    let case = different();
    let mut runs = case.runs();
    let end = runs[0].list.pop().unwrap();
    runs[0].list.resize(1_500, [9; 32]);
    runs[0].list.push(end);
    let true_ones = case.runs()[0].list.len() - 1;
    let claim = case.claim(&runs);
    let challenger = Address::generate(&case.world.env);
    assert!(!case.contest(claim, &challenger, true_ones - 1, 1_501));
    // The rewrite comes after the original, in the second entry.
    for slice in 0..runs[1].list.len() {
        assert!(!case.contest(claim, &challenger, 1_501 + slice, 1_501), "slice {slice} of the rewrite");
    }
    assert!(case.contest(claim, &challenger, true_ones, 1_501));
}

/// A later finder waits for an earlier long claim, and is paid as soon as it turns out to be false.
#[test]
fn a_false_claim_cannot_take_the_place_of_a_true_one() {
    let case = different();
    let World { contract, hunter, author, env, .. } = &case.world;
    let (lie, last) = lie_about_the_original(&case);
    let slices = lie[0].list.len();
    let claim = case.claim(&lie);
    let honest = wins_a_trial(&case, claim + 1);
    assert_eq!(refused!(contract.try_settle(&case.pact)), Error::TooEarlyToSettle);

    // Whoever proves it false, the author included, the one who had to wait gets half of the bond.
    let challenger = Address::generate(env);
    assert!(case.contest(claim, &challenger, last, slices));
    assert_eq!([&challenger, &honest, author, hunter].map(|who| case.balance(who)), [BOND / 2, 0, 0, 0]);
    contract.settle(&case.pact);
    assert_eq!(case.balance(&honest), REWARD + BOND / 2);
    assert_eq!(case.balance(&contract.address), 0);
}

/// Runs that say something else about how the original ends. Also returns the slice that is false.
fn lie_about_the_original(case: &Case) -> ([Run; 2], usize) {
    let mut runs = case.runs();
    runs[0].ending.checkpoint.state.registers[10] = 1;
    *runs[0].list.last_mut().unwrap() = runs[0].ending.hash(&Sha);
    let last = runs[0].list.len() - 1;
    (runs, last)
}

/// Somebody shows a difference in a trial.
fn wins_a_trial(case: &Case, number: u32) -> Address {
    let World { contract, env, .. } = &case.world;
    let honest = Address::generate(env);
    // On 1 the counter runs half as long as on 2, which is still too long for one call.
    case.world.commit(case.pact, &honest, &[1]);
    case.world.wait(DELAY);
    let trial = contract.trial_open(&case.pact, &honest, &case.world.salt(), &case.world.bytes(&[1]));
    assert_eq!(trial, number, "trials and long claims share their numbers");
    rule(case, trial);
    honest
}

/// Runs a trial to its end.
fn rule(case: &Case, trial: u32) {
    let World { contract, env, .. } = &case.world;
    env.cost_estimate().disable_resource_limits();
    env.cost_estimate().budget().reset_unlimited();
    while !matches!(contract.trial(&case.pact, &trial).stage, faux_jumeaux::Stage::Ruled(_)) {
        contract.trial_step(&case.pact, &trial, &10_000_000);
    }
}

/// Of two claims, the one opened first is paid; the bond of the other one still comes back.
#[test]
fn the_first_of_two_true_claims_is_paid() {
    let case = different();
    let World { contract, env, hunter, .. } = &case.world;
    let runs = case.runs();
    let first = case.claim(&runs);
    let second_hunter = Address::generate(env);
    case.world.give(&second_hunter, BOND);
    let second = case.claim_as(&second_hunter, &runs);

    case.wait_for_the_end();
    contract.long_settle(&case.pact, &second);
    assert_eq!(case.balance(&second_hunter), BOND, "has to wait for the first");
    contract.long_settle(&case.pact, &first);
    assert_eq!([hunter, &second_hunter].map(|who| case.balance(who)), [BOND + REWARD, BOND]);
    assert_eq!(case.balance(&contract.address), 0);
}

/// Goes past the last ledger at which anybody has to wait for this claim.
fn wait_until_it_expires(case: &Case, claim: u32) {
    let expires = case.world.contract.long_claim(&case.pact, &claim).expires;
    let left = expires - case.world.env.ledger().sequence();
    case.world.wait(left + 1);
}

/// If the first does not come for its money in time, the second does not have to wait for ever.
#[test]
fn a_claim_nobody_settles_does_not_block_the_others() {
    let case = different();
    let World { contract, hunter, .. } = &case.world;
    let claim = case.claim(&case.runs());
    let left = contract.long_claim(&case.pact, &claim).expires - case.world.env.ledger().sequence();
    assert_eq!(left, WINDOW + CONTEST + DELAY + REVEAL_GRACE + SETTLE_GRACE);
    let second = wins_a_trial(&case, claim + 1);
    wait_until_it_expires(&case, claim);
    contract.settle(&case.pact);
    contract.long_settle(&case.pact, &claim);
    assert_eq!([hunter, &second].map(|who| case.balance(who)), [BOND, REWARD]);
    assert_eq!(contract.pact(&case.pact).trials.answered, 0);
}

/// Nor can the first come back for the prize later, before the second has collected it.
#[test]
fn a_claim_settled_too_late_only_gets_its_bond_back() {
    let case = different();
    let World { contract, hunter, .. } = &case.world;
    let claim = case.claim(&case.runs());
    let second = wins_a_trial(&case, claim + 1);
    wait_until_it_expires(&case, claim);
    contract.long_settle(&case.pact, &claim);
    contract.settle(&case.pact);
    assert_eq!([hunter, &second].map(|who| case.balance(who)), [BOND, REWARD]);
}

/// A difference shown in one transaction comes after every long claim opened before.
#[test]
fn a_quick_claim_does_not_overtake_a_long_one() {
    let echo = echo_with(&[]);
    let case = Case::new(World::new(), echo, echo_but_on_42(&[addi(T0, 0, 43)]), &[42]);
    let World { contract, hunter, env, .. } = &case.world;
    let claim = case.claim(&case.runs());
    let quick = Address::generate(env);
    case.world.commit(case.pact, &quick, &[42]);
    case.world.wait(DELAY);
    assert!(contract.reveal(&case.pact, &quick, &case.world.salt(), &case.world.bytes(&[42])).difference);
    assert_eq!(refused!(contract.try_settle(&case.pact)), Error::TooEarlyToSettle);
    case.wait_for_the_end();
    contract.long_settle(&case.pact, &claim);
    assert_eq!([hunter, &quick].map(|who| case.balance(who)), [BOND + REWARD, 0]);
}

/// However late a claim nobody contested is settled, the author cannot be paid before.
#[test]
fn a_claim_settled_late_is_still_paid() {
    let case = different();
    let World { contract, hunter, author, .. } = &case.world;
    let claim = case.claim(&case.runs());
    wait_until_it_expires(&case, claim);
    case.world.wait(DAY);
    // The deadline of the pact has long passed too.
    assert_eq!(refused!(contract.try_release(&case.pact)), Error::TooEarlyToRelease);
    contract.long_settle(&case.pact, &claim);
    assert_eq!([hunter, author].map(|who| case.balance(who)), [BOND + REWARD, 0]);
    assert_eq!(refused!(contract.try_release(&case.pact)), Error::AlreadyPaid);
}

/// Nor does a claim that was proven false keep the author waiting.
#[test]
fn a_false_claim_does_not_block_the_release() {
    let case = different();
    let World { contract, author, .. } = &case.world;
    let (lie, last) = lie_about_the_original(&case);
    let claim = case.claim(&lie);
    assert!(case.contest(claim, author, last, lie[0].list.len()));
    let pact = contract.pact(&case.pact);
    let deadline = pact.claim_until + pact.terms.reveal_delay + REVEAL_GRACE;
    case.world.wait(deadline - case.world.env.ledger().sequence());
    assert_eq!(refused!(contract.try_release(&case.pact)), Error::TooEarlyToRelease);
    case.world.wait(1);
    contract.release(&case.pact);
    assert_eq!(case.balance(author), AMOUNT + BOND);
}

/// Even one announced at the last moment and shown at the last moment, in a pact with the longest delay.
#[test]
fn a_contest_is_kept_until_it_can_be_shown() {
    let slow = |terms: &mut Terms| (terms.reveal_delay, terms.contest_window) = (DAY, 2 * DAY);
    let case = Case::with(World::new(), counter(1), counter(2), &[2], slow);
    let (lie, last) = lie_about_the_original(&case);
    let claim = case.claim(&lie);
    let (challenger, salt) = (Address::generate(&case.world.env), case.world.salt());
    case.world.wait(2 * DAY);
    let proof = prove(&case.files[0], &case.input, last);
    case.announce(claim, &challenger, last as u32, &salt, &proof);
    case.world.wait(DAY + REVEAL_GRACE);
    let proof = case.world.bytes(&proof);
    assert!(case.world.contract.contest(&case.pact, &claim, &challenger, &salt, &(last as u32), &proof));
}

#[test]
fn a_pact_says_whether_it_takes_long_claims() {
    let world = World::new();
    let (original, rewrite) = (counter(1), counter(2));
    let mut terms = world.terms(&original, &rewrite);
    let propose = |terms: &faux_jumeaux::Terms| refused!(world.contract.try_propose(&77, terms));
    let week = 7 * DAY;
    for (bond, window) in [(0, 100), (100, 0), (1, 100), (-5, 100), (-5, 0), (100, MIN_CONTEST_WINDOW + DELAY - 1), (100, week + 1)] {
        (terms.bond, terms.contest_window) = (bond, window);
        assert_eq!(propose(&terms), Error::BadContestWindow, "bond {bond}, window {window}");
    }
    (terms.bond, terms.contest_window) = (0, 0);
    let pact = world.propose(&terms);
    world.contract.accept(&pact);
    world.commit(pact, &world.hunter, &[2]);
    world.wait(DELAY);
    let open = world.contract.try_long_open(&pact, &world.hunter, &world.salt(), &world.bytes(&[2]), &5, &5);
    assert_eq!(refused!(open), Error::NoLongClaims);
}

/// Running out of memory is only worth a long claim in a pact that says so.
#[test]
fn a_memory_clause_holds_for_long_claims() {
    let dodge = echo_but_on_42(&[addi(A7, 0, call::OUT_OF_MEMORY as i32), ECALL]);
    for (factor, expected) in [(0, Err(Error::NoDifference)), (4, Ok(Verdict::RewriteTooHungry))] {
        let clause = |terms: &mut Terms| terms.memory_factor = factor;
        let case = Case::with(World::new(), echo_with(&[]), dodge.clone(), &[42], clause);
        let runs = case.runs();
        let claim = case.open([1, 1]);
        case.send_list(claim, &runs);
        let [original, rewrite] = [0, 1].map(|side| case.world.bytes(&runs[side].ending.to_bytes()));
        let contract = &case.world.contract;
        let answer = contract.try_long_answer(&case.pact, &claim, &original, &rewrite);
        let verdict = answer.map(|report| report.unwrap().verdict).map_err(|error| error.unwrap());
        assert_eq!(verdict, expected);
        if expected.is_ok() {
            case.wait_for_the_end();
            contract.long_settle(&case.pact, &claim);
            assert_eq!(contract.pact(&case.pact).status, Status::Paid);
        }
    }
}

/// A rewrite that ends, but after too many steps, is as different as one that never does.
#[test]
fn a_rewrite_that_ends_too_late_is_too_slow() {
    // Both say the same thing. The second one counts for much longer first, all of it in its first slice.
    let slow = echo_but_on_42(&[lui(T1, 0x3_0000), addi(T1, T1, -1), bne(T1, 0, -1)]);
    let case = Case::new(World::new(), echo_with(&[]), slow, &[42]);
    let runs = case.runs();
    assert_eq!((runs[1].list.len(), runs[1].ending.checkpoint.stop), (1, Stop::Exit));
    let claim = case.claim(&runs);
    let LongStage::Answered(report, _) = case.stage(claim) else { panic!() };
    assert_eq!(report.verdict, Verdict::RewriteTooSlow);
}
