//! What the contract leaves on the ledger: the events that hunters, watchmen and the page listen to, how
//! long each entry is kept, and the limits we publish.

mod common;

use common::{
    asm::*, claims::*, echo_but_on_42, echo_with, World, AMOUNT, CLAIM_WINDOW, DEADLINE, DELAY, WINDOW,
};
use faux_jumeaux::events::*;
use faux_jumeaux::{Error, LongStage, Side, Stage, Terms, DAY};
use soroban_sdk::testutils::storage::{Instance as _, Persistent as _, Temporary as _};
use soroban_sdk::testutils::{Address as _, ContractEvents, Events as _};
use soroban_sdk::{Address, BytesN, Event as _, Symbol};

const REWARD: i128 = AMOUNT * 6 / 10;

fn echo() -> Vec<u8> {
    echo_with(&[])
}

/// Answers 43 when it is given 42.
fn wrong_on_42() -> Vec<u8> {
    echo_but_on_42(&[addi(T0, 0, 43)])
}

/// The echo, after more than a hundred thousand steps.
fn slow_echo() -> Vec<u8> {
    echo_with(&[lui(T1, 0x1_0000), addi(T1, T1, -1), bne(T1, 0, -1)])
}

macro_rules! refused {
    ($call:expr) => {
        $call.err().expect("should have been refused").expect("should have been a named error")
    };
}

/// What the contract published during the last call to anything.
fn heard(world: &World) -> ContractEvents {
    world.env.events().all().filter_by_contract(&world.contract.address)
}

/// It published these events, in this order, and no other.
macro_rules! told {
    ($world:expr;) => { assert_eq!(heard($world).events(), &[]) };
    ($world:expr; $($event:expr),* $(,)?) => { told!($world, heard($world); $($event),*) };
    ($world:expr, $heard:expr; $($event:expr),* $(,)?) => {{
        let (heard, env, contract) = ($heard, &$world.env, &$world.contract.address);
        assert_eq!(heard.events(), &[$($event.to_xdr(env, contract)),*][..]);
    }};
}

fn paid(world: &World, pact: u64, to: &Address, amount: i128) -> Paid {
    Paid { pact, to: to.clone(), token: world.token.address.clone(), amount, delivered: true }
}

fn hash(world: &World, input: &[u8]) -> BytesN<32> {
    world.env.crypto().sha256(&world.bytes(input)).into()
}

#[test]
fn a_pact_tells_its_whole_story() {
    let world = &World::new();
    let World { contract, client, author, hunter, .. } = world;
    let program = world.publish(&echo());
    told!(world; ProgramPublished { program, size: echo().len() as u32 });
    world.publish(&echo());
    told!(world;);

    let terms = world.terms(&echo(), &wrong_on_42());
    let proposed = |pact| PactProposed {
        pact,
        client: client.clone(),
        author: author.clone(),
        token: world.token.address.clone(),
        amount: AMOUNT,
    };
    let pact = world.propose(&terms);
    told!(world; proposed(pact));
    contract.cancel(&pact);
    told!(world; PactCancelled { pact }, paid(world, pact, client, AMOUNT));

    let pact = world.propose(&terms);
    contract.accept(&pact);
    told!(world; PactAccepted { pact, claim_until: DEADLINE });
    for input in [41, 42] {
        world.commit(pact, hunter, &[input]);
        told!(world; ClaimCommitted { pact, commitment: world.commitment(pact, hunter, &[input]) });
    }
    world.wait(DELAY);
    let ruled = |report| ClaimRuled { pact, hunter: hunter.clone(), report };
    let report = contract.reveal(&pact, hunter, &world.salt(), &world.bytes(&[41]));
    told!(world; ruled(report));
    let report = contract.reveal(&pact, hunter, &world.salt(), &world.bytes(&[42]));
    let rest = AMOUNT - REWARD;
    told!(world; ruled(report), paid(world, pact, hunter, REWARD), paid(world, pact, client, rest));

    let pact = world.open(&echo(), &wrong_on_42());
    world.wait(CLAIM_WINDOW + DELAY + 120 + 1);
    contract.release(&pact);
    told!(world; PactReleased { pact }, paid(world, pact, author, AMOUNT));
}

#[test]
fn a_trial_tells_how_far_it_is_and_who_has_to_wait() {
    let world = &World::new();
    let World { contract, client, hunter, env, .. } = world;
    let pact = world.open(&slow_echo(), &wrong_on_42());
    let open = |who: &Address, input: u8| {
        world.commit(pact, who, &[input]);
        world.wait(DELAY);
        contract.trial_open(&pact, who, &world.salt(), &world.bytes(&[input]))
    };
    let slow = Address::generate(env);
    let trial = open(&slow, 7);
    let first = trial;
    let expires = env.ledger().sequence() + WINDOW;
    told!(world; TrialOpened { pact, trial, hunter: slow.clone(), input: hash(world, &[7]), expires });
    open(&slow, 8);
    let expires = env.ledger().sequence() + WINDOW;

    let trial = open(hunter, 42);
    let advanced = |side, steps| TrialAdvanced { pact, trial, side, steps };
    let Stage::Original(steps) = contract.trial_step(&pact, &trial, &50_000).stage else { panic!() };
    told!(world; advanced(Side::Original, steps));
    let Stage::Rewrite(original, 0) = contract.trial_step(&pact, &trial, &200_000).stage else { panic!() };
    told!(world; advanced(Side::Original, original.steps));
    let Stage::Ruled(report) = contract.trial_step(&pact, &trial, &200_000).stage else { panic!() };
    told!(world;
        advanced(Side::Rewrite, report.rewrite.steps),
        ClaimRuled { pact, hunter: hunter.clone(), report },
        WinnerWaits { pact, hunter: hunter.clone(), waits_until: expires },
    );

    // One of the earlier trials ends without a difference. That is no news about the winner.
    contract.trial_step(&pact, &first, &200_000);
    let Stage::Ruled(report) = contract.trial_step(&pact, &first, &200_000).stage else { panic!() };
    let steps = report.rewrite.steps;
    told!(world;
        TrialAdvanced { pact, trial: first, side: Side::Rewrite, steps },
        ClaimRuled { pact, hunter: slow, report },
    );
    world.wait(WINDOW);
    contract.settle(&pact);
    told!(world; paid(world, pact, hunter, REWARD), paid(world, pact, client, AMOUNT - REWARD));
}

#[test]
fn a_long_claim_tells_what_a_watchman_needs() {
    // The echo takes one slice.
    let case = Case::new(World::new(), echo(), wrong_on_42(), &[42]);
    let (world, pact) = (&case.world, case.pact);
    let World { contract, client, author, hunter, env, .. } = world;
    let runs = case.runs();

    let claim = case.open([1, 1]);
    told!(world; LongOpened { pact, claim, hunter: hunter.clone(), input: hash(world, &[42]), slices: 2 });
    case.send_list(claim, &runs);
    told!(world;);
    contract.long_withdraw(&pact, &claim);
    told!(world; paid(world, pact, hunter, BOND));

    // A true claim, and somebody who doubts it.
    let claim = case.claim(&runs);
    let events = heard(world);
    let contest_until = env.ledger().sequence() + CONTEST;
    let LongStage::Answered(report, until) = case.stage(claim) else { panic!() };
    assert_eq!(until, contest_until);
    told!(world, events; LongAnswered { pact, claim, report: report.clone(), contest_until });
    let doubter = Address::generate(env);
    let replayed = |claim, was_false| {
        SliceReplayed { pact, claim, challenger: doubter.clone(), slice: 1, was_false }
    };
    assert!(!case.contest(claim, &doubter, 1, 1));
    told!(world; replayed(claim, false));

    // A false one.
    let mut lie = runs.clone();
    lie[1].ending.checkpoint.state.registers[10] = 5;
    lie[1].list[0] = lie[1].ending.hash(&Sha);
    let liar = Address::generate(env);
    world.give(&liar, BOND);
    let false_claim = case.claim_as(&liar, &lie);
    assert!(case.contest(false_claim, &doubter, 1, 1));
    let half = BOND / 2;
    told!(world;
        replayed(false_claim, true),
        paid(world, pact, &doubter, half),
        paid(world, pact, author, half),
    );

    case.wait_for_the_end();
    contract.long_settle(&pact, &claim);
    told!(world;
        paid(world, pact, hunter, BOND),
        ClaimRuled { pact, hunter: hunter.clone(), report },
        paid(world, pact, hunter, REWARD),
        paid(world, pact, client, AMOUNT - REWARD),
    );
}

/// How long the contract keeps an entry from now on, in ledgers.
macro_rules! kept {
    ($world:expr, $storage:ident, $name:literal $(, $part:expr)*) => {{
        let World { env, contract, .. } = $world;
        let key = (Symbol::new(env, $name), $($part.clone()),*);
        env.as_contract(&contract.address, || env.storage().$storage().get_ttl(&key))
    }};
}

#[test]
fn a_pact_is_kept_until_the_last_payment() {
    let world = &World::new();
    let long = |terms: &mut Terms| {
        terms.claim_window = 100 * DAY;
        (terms.bond, terms.contest_window) = (BOND, CONTEST);
    };
    let mut terms = world.terms(&echo(), &wrong_on_42());
    long(&mut terms);
    let pact = world.propose(&terms);
    // The claims, the last reveal, the longest claim made then with its contests, a day to settle it for
    // its hunter, and one more for anybody.
    let life = 100 * DAY + DELAY + 120 + (WINDOW + CONTEST + DELAY + 120 + DAY) + DAY;
    let check = || {
        assert_eq!(kept!(world, persistent, "Pact", pact), life);
        assert_eq!(kept!(world, persistent, "Program", terms.original), life);
        assert_eq!(kept!(world, persistent, "Program", terms.rewrite), life);
        assert_eq!(world.env.as_contract(&world.contract.address, || world.env.storage().instance().get_ttl()), life);
    };
    check();
    // The author takes a while: the time starts again.
    world.wait(20 * DAY);
    world.contract.accept(&pact);
    check();

    // Without long claims, a pact has no contests to wait for.
    let pact = world.propose(&world.terms(&echo(), &wrong_on_42()));
    assert_eq!(kept!(world, persistent, "Pact", pact), CLAIM_WINDOW + DELAY + 120 + WINDOW + DAY);
    // Anybody can pay for more.
    world.contract.keep_alive(&pact, &(150 * DAY));
    assert_eq!(kept!(world, persistent, "Pact", pact), 150 * DAY);
}

#[test]
fn a_claim_is_kept_as_long_as_somebody_may_need_it() {
    let case = Case::new(World::new(), slow_echo(), wrong_on_42(), &[42]);
    let (world, pact) = (&case.world, case.pact);
    let commitment = world.commitment(pact, &world.hunter, &[42]);
    world.contract.commit(&pact, &commitment);
    assert_eq!(kept!(world, temporary, "Commitment", pact, commitment), DELAY + DAY);

    // In a trial, everything goes at the end, except how it ended.
    world.wait(DELAY);
    let trial = world.contract.trial_open(&pact, &world.hunter, &world.salt(), &world.bytes(&[42]));
    assert_eq!(kept!(world, temporary, "TrialInput", pact, trial), WINDOW + 1);
    assert_eq!(kept!(world, temporary, "Trial", pact, trial), WINDOW + 1 + DAY);
    world.wait(300);
    world.contract.trial_step(&pact, &trial, &50_000);
    assert_eq!(kept!(world, temporary, "TrialRun", pact, trial, Side::Original), WINDOW - 300 + 1);
    assert_eq!(kept!(world, temporary, "TrialPage", pact, trial, 4u32), WINDOW - 300 + 1);
    assert_eq!(kept!(world, temporary, "Trial", pact, trial), WINDOW - 300 + 1 + DAY);

    // The list of a long claim can be read until long after the last contest.
    let runs = case.runs();
    let claim = case.open([1, 1]);
    let life = WINDOW + CONTEST + DELAY + 120 + DAY + DAY;
    assert_eq!(world.contract.long_claim(&pact, &claim).expires, world.env.ledger().sequence() + life - DAY);
    assert_eq!(kept!(world, temporary, "LongInput", pact, claim), life);
    assert_eq!(kept!(world, persistent, "Long", pact, claim), life);
    world.wait(400);
    case.send_list(claim, &runs);
    assert_eq!(kept!(world, temporary, "LongList", pact, claim, 0u32), life - 400);
}

/// The numbers of the README and of the page. Changing one is a decision, not an accident.
#[test]
fn the_limits_are_those_we_publish() {
    use faux_jumeaux::*;
    assert_eq!((MAX_PROGRAM, MAX_INPUT), (65_000, 60_000));
    assert_eq!((STEPS_PER_TRANSACTION, LONGEST_TRIAL, MAX_STEP_LIMIT), (1_100_000, 200_000_000, 1_000_000_000));
    assert_eq!((DAY, PROGRAM_LIFE, MAX_CLAIM_WINDOW), (17_280, 1_555_200, 6_324_480));
    assert_eq!((REVEAL_GRACE, COMMITMENT_LIFE, SETTLE_GRACE), (120, 17_280, 17_280));
    assert_eq!((MIN_TRIAL_WINDOW, MAX_TRIAL_WINDOW, MIN_CONTEST_WINDOW), (120, 120_960, 24));
    assert_eq!((MAX_SLICES, RECORDS_PER_ENTRY), (16_384, 1_024));
}

/// Terms are good up to the limit, and refused one unit further.
#[test]
fn terms_may_go_to_the_limit_and_not_beyond() {
    let world = &World::new();
    let good = world.terms(&echo(), &wrong_on_42());
    let mut number = 1_000;
    let mut propose = |change: &dyn Fn(&mut Terms)| {
        let mut terms = good.clone();
        terms.amount = 1;
        change(&mut terms);
        number += 1;
        world.contract.try_propose(&number, &terms).map(|_| ()).map_err(|error| error.unwrap())
    };
    let year = 366 * DAY;
    let week = 7 * DAY;
    assert_eq!(propose(&|t| t.hunter_share = 10_000), Ok(()));
    assert_eq!(propose(&|t| t.hunter_share = 1), Ok(()));
    assert_eq!(propose(&|t| t.claim_window = 1), Ok(()));
    assert_eq!(propose(&|t| t.claim_window = year), Ok(()));
    assert_eq!(propose(&|t| t.claim_window = year + 1), Err(Error::BadClaimWindow));
    assert_eq!(propose(&|t| t.reveal_delay = 1), Ok(()));
    assert_eq!(propose(&|t| t.reveal_delay = DAY), Ok(()));
    assert_eq!(propose(&|t| t.reveal_delay = DAY + 1), Err(Error::BadRevealDelay));
    assert_eq!(propose(&|t| t.trial_window = week), Ok(()));
    assert_eq!(propose(&|t| t.trial_window = week + 1), Err(Error::BadTrialWindow));
    // Ten ledgers per million steps or part of a million, and 120 more, up to 200 million.
    for (steps, window) in [(1, 130), (1_000_000, 130), (1_000_001, 140), (200_000_000, 2_120), (1_000_000_000, 2_120)] {
        assert_eq!(propose(&|t| (t.max_steps, t.trial_window) = (steps, window)), Ok(()));
        let shorter = propose(&|t| (t.max_steps, t.trial_window) = (steps, window - 1));
        assert_eq!(shorter, Err(Error::BadTrialWindow), "{steps} steps");
    }
    assert_eq!(propose(&|t| (t.max_steps, t.trial_window) = (1_000_000_001, week)), Err(Error::BadStepLimit));
    // The bond must be worth sharing, and the contests must last.
    let long = |bond, window| move |t: &mut Terms| (t.bond, t.contest_window) = (bond, window);
    assert_eq!(propose(&long(2, DELAY + 24)), Ok(()));
    assert_eq!(propose(&long(2, week)), Ok(()));
    for (bond, window) in [(2, DELAY + 23), (2, week + 1), (1, week), (0, week), (-1, week), (2, 0), (1, 0), (-1, 0)] {
        assert_eq!(propose(&long(bond, window)), Err(Error::BadContestWindow), "bond {bond}, window {window}");
    }
}

/// A token of which anybody has as much as they say.
mod endless_token {
    use soroban_sdk::{contract, contractimpl, Address, Env};

    #[contract]
    pub struct EndlessToken;

    #[contractimpl]
    impl EndlessToken {
        pub fn balance(env: Env, id: Address) -> i128 {
            env.storage().instance().get(&id).unwrap_or(0)
        }

        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            let (sender, receiver) = (Self::balance(env.clone(), from.clone()), Self::balance(env.clone(), to.clone()));
            env.storage().instance().set(&from, &sender.checked_sub(amount).unwrap());
            env.storage().instance().set(&to, &receiver.checked_add(amount).unwrap());
        }
    }
}

/// The largest amount can still be shared out.
#[test]
fn an_amount_may_go_to_the_limit_and_not_beyond() {
    let world = &World::new();
    let World { contract, hunter, client, env, .. } = world;
    let token = env.register(endless_token::EndlessToken, ());
    let largest = i128::MAX / 10_000;
    let terms = Terms { token: token.clone(), amount: largest + 1, ..world.terms(&echo(), &wrong_on_42()) };
    assert_eq!(refused!(contract.try_propose(&99, &terms)), Error::BadAmount);
    let pact = world.propose(&Terms { amount: largest, ..terms });
    contract.accept(&pact);
    world.commit(pact, hunter, &[42]);
    world.wait(DELAY);
    assert!(contract.reveal(&pact, hunter, &world.salt(), &world.bytes(&[42])).difference);
    let balance = |who| endless_token::EndlessTokenClient::new(env, &token).balance(who);
    let reward = largest / 10 * 6 + largest % 10 * 6 / 10;
    assert_eq!([hunter, client, &contract.address].map(balance), [reward, -reward, 0]);
}

/// The same for what is published and shown.
#[test]
fn files_may_go_to_the_limit_and_not_beyond() {
    let world = &World::new();
    let World { contract, hunter, .. } = world;
    let mut largest = echo();
    let data = 65_000 - largest.len();
    largest[12..16].copy_from_slice(&(data as u32).to_le_bytes());
    largest.resize(65_000, 0);
    let name = world.publish(&largest);
    assert!(contract.has_program(&name));
    assert!(!contract.has_program(&BytesN::from_array(&world.env, &[0; 32])));
    largest.push(0);
    assert_eq!(refused!(contract.try_publish(&world.bytes(&largest))), Error::ProgramTooLarge);

    let mut terms = world.terms(&echo(), &wrong_on_42());
    (terms.bond, terms.contest_window) = (BOND, CONTEST);
    let pact = world.propose(&terms);
    contract.accept(&pact);
    world.give(hunter, BOND);
    for (length, fits) in [(60_000, true), (60_001, false)] {
        let input = vec![42; length];
        let bytes = world.bytes(&input);
        let salt = world.salt();
        let commit = || {
            world.commit(pact, hunter, &input);
            world.wait(DELAY);
        };
        commit();
        let trial = contract.try_trial_open(&pact, hunter, &salt, &bytes);
        if !fits {
            assert_eq!(refused!(trial), Error::InputTooLong);
            assert_eq!(refused!(contract.try_long_open(&pact, hunter, &salt, &bytes, &1, &1)), Error::InputTooLong);
            assert_eq!(refused!(contract.try_reveal(&pact, hunter, &salt, &bytes)), Error::InputTooLong);
            break;
        }
        assert!(trial.is_ok());
        commit();
        // The longest list, too.
        assert!(contract.try_long_open(&pact, hunter, &salt, &bytes, &16_383, &1).is_ok());
        commit();
        assert!(contract.try_duel(&terms.original, &terms.rewrite, &bytes, &1_000, &0).is_ok());
    }
}
