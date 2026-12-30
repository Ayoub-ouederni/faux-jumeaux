//! The life of a pact, the refusals, and attempts to cheat with claims.

mod common;

use common::{asm::*, echo_but_on_42, echo_with, World, AMOUNT, CLAIM_WINDOW, DEADLINE, DELAY};
use faux_jumeaux::{Error, Status, DAY, PROGRAM_LIFE, REVEAL_GRACE};
use soroban_sdk::testutils::storage::{Instance as _, Persistent as _};
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::{Address, BytesN, Symbol};

fn echo() -> Vec<u8> {
    echo_with(&[])
}

/// Answers 43 when it is given 42.
fn wrong_on_42() -> Vec<u8> {
    echo_but_on_42(&[addi(T0, 0, 43)])
}

/// Unwraps the named error of a refused call.
macro_rules! refused {
    ($call:expr) => {
        $call.err().expect("should have been refused").expect("should have been a named error")
    };
}

#[test]
fn the_author_is_paid_when_nobody_finds_anything() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let last = DEADLINE + DELAY + REVEAL_GRACE;
    world.env.ledger().set_sequence_number(last);
    assert_eq!(refused!(world.contract.try_release(&pact)), Error::TooEarlyToRelease);
    world.wait(1);
    world.contract.release(&pact);
    assert_eq!(world.balances(), [9 * AMOUNT, AMOUNT, 0, 0]);
    assert_eq!(world.contract.pact(&pact).status, Status::Released);
    assert_eq!(refused!(world.contract.try_release(&pact)), Error::AlreadyReleased);
}

#[test]
fn the_client_can_cancel_until_the_author_accepts() {
    let world = World::new();
    let pact = world.propose(&world.terms(&echo(), &wrong_on_42()));
    let early = refused!(world.contract.try_commit(&pact, &BytesN::from_array(&world.env, &[1; 32])));
    assert_eq!(early, Error::PactNotAccepted);
    world.contract.cancel(&pact);
    assert_eq!(world.balances(), [10 * AMOUNT, 0, 0, 0]);
    assert_eq!(refused!(world.contract.try_cancel(&pact)), Error::PactCancelled);
    assert_eq!(refused!(world.contract.try_accept(&pact)), Error::PactCancelled);

    let pact = world.open(&echo(), &wrong_on_42());
    assert_eq!(refused!(world.contract.try_cancel(&pact)), Error::PactAlreadyAccepted);
    assert_eq!(refused!(world.contract.try_accept(&pact)), Error::PactAlreadyAccepted);
    assert_eq!(refused!(world.contract.try_accept(&999)), Error::PactNotFound);
}

#[test]
fn a_slow_author_cannot_shorten_the_hunt() {
    let world = World::new();
    let pact = world.propose(&world.terms(&echo(), &wrong_on_42()));
    assert_eq!(world.contract.pact(&pact).claim_until, 0);
    // The author knows about the mistake, and waits until the client has forgotten the pact.
    world.wait(10 * CLAIM_WINDOW);
    world.contract.accept(&pact);
    let now = world.env.ledger().sequence();
    assert_eq!(world.contract.pact(&pact).claim_until, now + CLAIM_WINDOW);
    assert_eq!(refused!(world.contract.try_release(&pact)), Error::TooEarlyToRelease);
    world.wait(CLAIM_WINDOW);
    world.commit(pact, &world.hunter, &[42]);
    world.wait(DELAY);
    assert!(world.contract.reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&[42])).difference);
}

#[test]
fn a_number_serves_only_once() {
    let world = World::new();
    let terms = world.terms(&echo(), &wrong_on_42());
    let first = world.propose(&terms);
    assert_eq!(refused!(world.contract.try_propose(&first, &terms)), Error::NumberTaken);
    world.contract.cancel(&first);
    assert_eq!(refused!(world.contract.try_propose(&first, &terms)), Error::NumberTaken);
    world.contract.propose(&u64::MAX, &terms);
    assert_eq!(world.contract.pact(&u64::MAX).status, Status::Proposed);
    // Two were paid for, and one was cancelled.
    assert_eq!(world.balances(), [9 * AMOUNT, 0, 0, AMOUNT]);
}

#[test]
fn only_the_right_people_can_sign() {
    let world = World::new();
    let terms = world.terms(&echo(), &wrong_on_42());
    let pact = world.propose(&terms);
    world.contract.accept(&pact);
    assert_eq!(world.env.auths()[0].0, world.author);
    let pact = world.propose(&terms);
    world.contract.cancel(&pact);
    assert_eq!(world.env.auths()[0].0, world.client);

    // Without any signature, nothing moves.
    let pact = world.propose(&terms);
    world.env.set_auths(&[]);
    assert!(world.contract.try_propose(&99, &terms).is_err());
    assert!(world.contract.try_accept(&pact).is_err());
    assert!(world.contract.try_cancel(&pact).is_err());
}

#[test]
fn bad_terms_are_refused_by_name() {
    let world = World::new();
    let good = world.terms(&echo(), &wrong_on_42());
    let mut cases = vec![];
    let mut case = |error, change: &dyn Fn(&mut faux_jumeaux::Terms)| {
        let mut terms = good.clone();
        change(&mut terms);
        cases.push((terms, error));
    };
    case(Error::BadAmount, &|t| t.amount = 0);
    case(Error::BadAmount, &|t| t.amount = -1);
    case(Error::BadAmount, &|t| t.amount = i128::MAX);
    case(Error::BadShare, &|t| t.hunter_share = 0);
    case(Error::BadShare, &|t| t.hunter_share = 10_001);
    case(Error::BadClaimWindow, &|t| t.claim_window = 0);
    case(Error::BadClaimWindow, &|t| t.claim_window = u32::MAX);
    case(Error::BadRevealDelay, &|t| t.reveal_delay = 0);
    case(Error::BadRevealDelay, &|t| t.reveal_delay = u32::MAX);
    case(Error::BadStepLimit, &|t| t.max_steps = 0);
    case(Error::BadStepLimit, &|t| t.max_steps = u32::MAX);
    case(Error::BadTrialWindow, &|t| t.trial_window = 0);
    // Too short for 50 million steps.
    case(Error::BadTrialWindow, &|t| t.trial_window = 600);
    case(Error::BadTrialWindow, &|t| t.trial_window = u32::MAX);
    case(Error::SameProgram, &|t| t.rewrite = t.original.clone());
    case(Error::ProgramNotFound, &|t| t.rewrite = BytesN::from_array(&t.rewrite.env().clone(), &[0; 32]));
    for (terms, error) in cases {
        assert_eq!(refused!(world.contract.try_propose(&99, &terms)), error);
    }
    assert_eq!(world.balances(), [10 * AMOUNT, 0, 0, 0]);
}

/// A token that keeps one unit of every transfer for itself.
mod greedy_token {
    use soroban_sdk::{contract, contractimpl, Address, Env};

    #[contract]
    pub struct GreedyToken;

    #[contractimpl]
    impl GreedyToken {
        pub fn balance(env: Env, id: Address) -> i128 {
            env.storage().instance().get(&id).unwrap_or(0)
        }

        pub fn transfer(env: Env, _from: Address, to: Address, amount: i128) {
            let balance = Self::balance(env.clone(), to.clone());
            env.storage().instance().set(&to, &(balance + amount - 1));
        }
    }
}

#[test]
fn a_token_that_takes_a_fee_is_refused() {
    let world = World::new();
    let mut terms = world.terms(&echo(), &wrong_on_42());
    terms.token = world.env.register(greedy_token::GreedyToken, ());
    assert_eq!(refused!(world.contract.try_propose(&99, &terms)), Error::TokenTookAFee);
    assert_eq!(refused!(world.contract.try_accept(&99)), Error::PactNotFound);
}

#[test]
fn publishing_again_prolongs_the_life_of_a_program() {
    let world = World::new();
    let program = world.publish(&echo());
    // The program, and the contract with it.
    let life = || {
        world.env.as_contract(&world.contract.address, || {
            let key = (Symbol::new(&world.env, "Program"), program.clone());
            let storage = world.env.storage();
            assert_eq!(storage.instance().get_ttl(), storage.persistent().get_ttl(&key));
            storage.persistent().get_ttl(&key)
        })
    };
    assert_eq!(life(), PROGRAM_LIFE);
    world.wait(2 * DAY);
    assert_eq!(life(), PROGRAM_LIFE - 2 * DAY);
    assert_eq!(world.publish(&echo()), program);
    assert_eq!(life(), PROGRAM_LIFE);
}

#[test]
fn bad_programs_are_refused_by_name() {
    let world = World::new();
    let publish = |file: &[u8]| world.contract.try_publish(&world.bytes(file));
    let good = echo();
    let longer = [&good[..], &[0]].concat();
    let mut magic = good.clone();
    magic[0] = b'X';
    let mut data_over_code = good.clone();
    data_over_code[8..12].copy_from_slice(&16u32.to_le_bytes());
    let mut huge_code = good.clone();
    huge_code[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    for bad in [&[][..], &good[..10], &good[..good.len() - 1], &longer, &magic, &data_over_code, &huge_code] {
        assert_eq!(refused!(publish(bad)), Error::NotAProgram);
    }
    assert_eq!(refused!(publish(&vec![0; 65_001])), Error::ProgramTooLarge);
    // Publishing twice is harmless and gives the same name.
    assert_eq!(world.publish(&good), world.publish(&good));
    assert_eq!(world.publish(&good), world.env.crypto().sha256(&world.bytes(&good)).to_array());
}

#[test]
fn a_claim_must_wait_for_the_reveal_delay() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    world.commit(pact, &world.hunter, &[42]);
    let reveal = || world.contract.try_reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&[42]));
    assert_eq!(refused!(reveal()), Error::RevealTooEarly);
    world.wait(DELAY - 1);
    assert_eq!(refused!(reveal()), Error::RevealTooEarly);
    world.wait(1);
    assert!(reveal().unwrap().unwrap().difference);
}

#[test]
fn a_reveal_cannot_be_copied() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    world.commit(pact, &world.hunter, &[42]);
    world.wait(DELAY);
    // The thief sees the reveal go by, with its salt and input, and sends it under another name.
    let thief = Address::generate(&world.env);
    let stolen = world.contract.try_reveal(&pact, &thief, &world.salt(), &world.bytes(&[42]));
    assert_eq!(refused!(stolen), Error::NoSuchCommitment);
    // Committing now is possible, but the thief has to wait while the hunter's reveal goes through.
    world.commit(pact, &thief, &[42]);
    let hurried = world.contract.try_reveal(&pact, &thief, &world.salt(), &world.bytes(&[42]));
    assert_eq!(refused!(hurried), Error::RevealTooEarly);
    world.contract.reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&[42]));
    world.wait(DELAY);
    let late = world.contract.try_reveal(&pact, &thief, &world.salt(), &world.bytes(&[42]));
    assert_eq!(refused!(late), Error::AlreadyPaid);
    assert_eq!(world.token.balance(&thief), 0);
}

#[test]
fn copying_a_commitment_gives_nothing_and_blocks_nothing() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let commitment = world.commitment(pact, &world.hunter, &[42]);
    // The thief records the hunter's commitment first; the hunter's own transaction is then refused...
    world.contract.commit(&pact, &commitment);
    assert_eq!(refused!(world.contract.try_commit(&pact, &commitment)), Error::AlreadyCommitted);
    world.wait(DELAY);
    // ...but it does not matter: the claim is there, and only pays the hunter.
    assert!(world.contract.reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&[42])).difference);
    assert_eq!(world.token.balance(&world.hunter), AMOUNT * 6 / 10);
}

#[test]
fn a_claim_works_only_once_and_only_for_its_pact() {
    let world = World::new();
    let first = world.open(&echo(), &wrong_on_42());
    let second = world.open(&echo(), &wrong_on_42());
    world.commit(first, &world.hunter, &[42]);
    world.commit(first, &world.hunter, &[41]);
    world.wait(DELAY);
    let reveal = |pact: u64, input: &[u8]| {
        world.contract.try_reveal(&pact, &world.hunter, &world.salt(), &world.bytes(input))
    };
    assert_eq!(refused!(reveal(second, &[42])), Error::NoSuchCommitment);
    assert_eq!(refused!(reveal(first, &[43])), Error::NoSuchCommitment);
    // A refused claim uses its commitment up.
    assert!(!reveal(first, &[41]).unwrap().unwrap().difference);
    assert_eq!(refused!(reveal(first, &[41])), Error::NoSuchCommitment);
    // So does a paid one, which also closes the pact.
    assert!(reveal(first, &[42]).unwrap().unwrap().difference);
    assert_eq!(refused!(reveal(first, &[42])), Error::AlreadyPaid);
    assert_eq!(refused!(world.contract.try_release(&first)), Error::AlreadyPaid);
    // The other pact still has its money.
    assert_eq!(world.token.balance(&world.contract.address), AMOUNT);
}

#[test]
fn a_claim_made_at_the_last_moment_can_still_be_revealed() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    world.env.ledger().set_sequence_number(DEADLINE);
    world.commit(pact, &world.hunter, &[42]);
    world.commit(pact, &world.hunter, &[41]);
    world.wait(1);
    let late = world.contract.try_commit(&pact, &BytesN::from_array(&world.env, &[1; 32]));
    assert_eq!(refused!(late), Error::ClaimsClosed);
    world.env.ledger().set_sequence_number(DEADLINE + DELAY + REVEAL_GRACE);
    assert!(world.contract.reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&[42])).difference);

    let pact = world.propose(&faux_jumeaux::Terms {
        claim_window: 10,
        ..world.terms(&echo(), &wrong_on_42())
    });
    world.contract.accept(&pact);
    world.commit(pact, &world.hunter, &[42]);
    world.wait(10 + DELAY + REVEAL_GRACE + 1);
    let too_late = world.contract.try_reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&[42]));
    assert_eq!(refused!(too_late), Error::RevealTooLate);
}

#[test]
fn a_long_input_is_refused() {
    let world = World::new();
    let pact = world.open(&echo(), &wrong_on_42());
    let input = vec![0; 60_001];
    world.commit(pact, &world.hunter, &input);
    world.wait(DELAY);
    let refusal = world.contract.try_reveal(&pact, &world.hunter, &world.salt(), &world.bytes(&input));
    assert_eq!(refused!(refusal), Error::InputTooLong);
}

#[test]
fn money_that_cannot_be_delivered_waits_for_its_owner() {
    let world = World::new();
    // A classic account that never opened a trustline for this token, as a new hunter may well be.
    let hunter = Address::from_string(&soroban_sdk::String::from_str(
        &world.env,
        "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ",
    ));
    let pact = world.open(&echo(), &wrong_on_42());
    world.commit(pact, &hunter, &[42]);
    world.wait(DELAY);
    assert!(world.contract.reveal(&pact, &hunter, &world.salt(), &world.bytes(&[42])).difference);

    let reward = AMOUNT * 6 / 10;
    let token = &world.token.address;
    assert_eq!(world.contract.credit(token, &hunter), reward);
    assert_eq!(world.token.balance(&world.contract.address), reward);
    let other = world.contract.try_withdraw(token, &world.hunter, &world.hunter);
    assert_eq!(refused!(other), Error::NothingToWithdraw);
    world.contract.withdraw(token, &hunter, &world.hunter);
    assert_eq!(world.token.balance(&world.hunter), reward);
    assert_eq!(
        refused!(world.contract.try_withdraw(token, &hunter, &world.hunter)),
        Error::NothingToWithdraw
    );
}
