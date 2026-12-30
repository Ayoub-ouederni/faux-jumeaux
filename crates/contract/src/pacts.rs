//! The life of a pact, and its money.

use soroban_sdk::{token::TokenClient, Address, Env};

use crate::events::{Paid, PactAccepted, PactCancelled, PactProposed, PactReleased};
use crate::types::{Key, Pact, Status, Terms, Trials};
use crate::{
    long, programs, Error, BASIS_POINTS, DAY, LONGEST_TRIAL, MAX_CLAIM_WINDOW, MAX_STEP_LIMIT,
    MAX_TRIAL_WINDOW, MIN_CONTEST_WINDOW, MIN_TRIAL_WINDOW, REVEAL_GRACE, TRIAL_LEDGERS_PER_MILLION_STEPS,
};

pub fn load(env: &Env, id: u64) -> Result<Pact, Error> {
    env.storage().persistent().get(&Key::Pact(id)).ok_or(Error::PactNotFound)
}

pub fn save(env: &Env, id: u64, pact: &Pact) {
    env.storage().persistent().set(&Key::Pact(id), pact);
}

/// Loads a pact that still takes new claims, or says exactly why it does not.
pub fn load_open(env: &Env, id: u64) -> Result<Pact, Error> {
    let pact = load_unpaid(env, id)?;
    match pact.status {
        Status::Found(_) => Err(Error::DifferenceFound),
        _ => Ok(pact),
    }
}

/// Loads a pact whose money has not gone anywhere yet, or says exactly why it is not one.
pub fn load_unpaid(env: &Env, id: u64) -> Result<Pact, Error> {
    let pact = load(env, id)?;
    match pact.status {
        Status::Open | Status::Found(_) => Ok(pact),
        Status::Proposed => Err(Error::PactNotAccepted),
        Status::Paid => Err(Error::AlreadyPaid),
        Status::Released => Err(Error::AlreadyReleased),
        Status::Cancelled => Err(Error::PactCancelled),
    }
}

/// Loads a pact the author has not accepted yet.
fn load_proposed(env: &Env, id: u64) -> Result<Pact, Error> {
    let pact = load(env, id)?;
    match pact.status {
        Status::Proposed => Ok(pact),
        Status::Cancelled => Err(Error::PactCancelled),
        Status::Open | Status::Found(_) | Status::Paid | Status::Released => Err(Error::PactAlreadyAccepted),
    }
}

/// Last ledger at which a claim committed in time can still be revealed.
pub fn reveal_until(pact: &Pact) -> u32 {
    pact.claim_until + pact.terms.reveal_delay + REVEAL_GRACE
}

/// Ledgers a pact accepted now can last, and a day more to pay for it.
fn longest_life(terms: &Terms) -> u32 {
    terms.claim_window + terms.reveal_delay + REVEAL_GRACE + long::longest_life(terms) + DAY
}

fn check(env: &Env, terms: &Terms) -> Result<(), Error> {
    // The upper bound keeps the split below free of overflow.
    if terms.amount <= 0 || terms.amount > i128::MAX / BASIS_POINTS as i128 {
        return Err(Error::BadAmount);
    }
    if terms.hunter_share == 0 || terms.hunter_share > BASIS_POINTS {
        return Err(Error::BadShare);
    }
    if terms.claim_window == 0 || terms.claim_window > MAX_CLAIM_WINDOW {
        return Err(Error::BadClaimWindow);
    }
    if terms.reveal_delay == 0 || terms.reveal_delay > DAY {
        return Err(Error::BadRevealDelay);
    }
    if terms.max_steps == 0 || terms.max_steps > MAX_STEP_LIMIT {
        return Err(Error::BadStepLimit);
    }
    // Long enough for the longest duel these terms allow. Beyond, long claims take over.
    let needed = MIN_TRIAL_WINDOW
        + terms.max_steps.min(LONGEST_TRIAL).div_ceil(1_000_000) * TRIAL_LEDGERS_PER_MILLION_STEPS;
    if terms.trial_window < needed || terms.trial_window > MAX_TRIAL_WINDOW {
        return Err(Error::BadTrialWindow);
    }
    // Both or neither. The bond has to interest whoever checks, and be split in two.
    let shortest = terms.reveal_delay + MIN_CONTEST_WINDOW;
    let agreed = match terms.contest_window {
        0 => terms.bond == 0,
        window => terms.bond > 1 && (shortest..=MAX_TRIAL_WINDOW).contains(&window),
    };
    if !agreed {
        return Err(Error::BadContestWindow);
    }
    if terms.original == terms.rewrite {
        return Err(Error::SameProgram);
    }
    if !programs::exists(env, &terms.original) || !programs::exists(env, &terms.rewrite) {
        return Err(Error::ProgramNotFound);
    }
    Ok(())
}

pub fn propose(env: &Env, id: u64, terms: Terms) -> Result<(), Error> {
    terms.client.require_auth();
    check(env, &terms)?;
    if env.storage().persistent().has(&Key::Pact(id)) {
        return Err(Error::NumberTaken);
    }

    collect(env, &terms.token, &terms.client, terms.amount)?;
    PactProposed {
        pact: id,
        client: terms.client.clone(),
        author: terms.author.clone(),
        token: terms.token.clone(),
        amount: terms.amount,
    }
    .publish(env);
    let life = longest_life(&terms);
    save(env, id, &Pact { terms, claim_until: 0, status: Status::Proposed, trials: Trials::NONE, forfeited: 0 });
    keep_alive(env, id, life)
}

pub fn accept(env: &Env, id: u64) -> Result<(), Error> {
    let mut pact = load_proposed(env, id)?;
    pact.terms.author.require_auth();
    pact.status = Status::Open;
    pact.claim_until = env.ledger().sequence() + pact.terms.claim_window;
    save(env, id, &pact);
    PactAccepted { pact: id, claim_until: pact.claim_until }.publish(env);
    keep_alive(env, id, longest_life(&pact.terms))
}

pub fn cancel(env: &Env, id: u64) -> Result<(), Error> {
    let mut pact = load_proposed(env, id)?;
    pact.terms.client.require_auth();
    pact.status = Status::Cancelled;
    save(env, id, &pact);
    PactCancelled { pact: id }.publish(env);
    pay(env, id, &pact.terms.token, &pact.terms.client, pact.terms.amount);
    Ok(())
}

/// A difference was found: the hunter gets the agreed share and what liars lost, the client the rest.
pub fn pay_hunter(env: &Env, id: u64, mut pact: Pact, hunter: &Address) {
    pact.status = Status::Paid;
    save(env, id, &pact);
    let Terms { token, client, amount, hunter_share, .. } = &pact.terms;
    let reward = amount * *hunter_share as i128 / BASIS_POINTS as i128;
    pay(env, id, token, hunter, reward + pact.forfeited);
    pay(env, id, token, client, amount - reward);
}

/// Nobody found a difference in time: the author gets everything.
pub fn release(env: &Env, id: u64) -> Result<(), Error> {
    let mut pact = load_open(env, id)?;
    let now = env.ledger().sequence();
    if now <= reveal_until(&pact) || pact.trials.running_until(now) != 0 || pact.trials.answered != 0 {
        return Err(Error::TooEarlyToRelease);
    }
    pact.status = Status::Released;
    save(env, id, &pact);
    PactReleased { pact: id }.publish(env);
    pay(env, id, &pact.terms.token, &pact.terms.author, pact.terms.amount + pact.forfeited);
    Ok(())
}

/// Takes money in. `from` must have signed.
pub fn collect(env: &Env, token: &Address, from: &Address, amount: i128) -> Result<(), Error> {
    let token = TokenClient::new(env, token);
    let here = env.current_contract_address();
    let before = token.balance(&here);
    token.transfer(from, &here, &amount);
    if token.balance(&here) - before != amount {
        return Err(Error::TokenTookAFee);
    }
    Ok(())
}

/// Sends money out. If the token refuses (no trustline, frozen account), the amount is kept in the
/// name of the recipient: one account that cannot receive must never block a verdict.
pub fn pay(env: &Env, pact: u64, token: &Address, to: &Address, amount: i128) {
    if amount == 0 {
        return;
    }
    let here = env.current_contract_address();
    let sent = TokenClient::new(env, token).try_transfer(&here, to, &amount);
    let delivered = matches!(sent, Ok(Ok(())));
    if !delivered {
        let key = Key::Credit(token.clone(), to.clone());
        let credit: i128 = env.storage().persistent().get(&key).unwrap_or(0);
        env.storage().persistent().set(&key, &(credit + amount));
    }
    Paid { pact, to: to.clone(), token: token.clone(), amount, delivered }.publish(env);
}

pub fn withdraw(env: &Env, token: &Address, owner: &Address, to: &Address) -> Result<i128, Error> {
    owner.require_auth();
    let key = Key::Credit(token.clone(), owner.clone());
    let amount: i128 =
        env.storage().persistent().get(&key).ok_or(Error::NothingToWithdraw)?;
    env.storage().persistent().remove(&key);
    TokenClient::new(env, token).transfer(&env.current_contract_address(), to, &amount);
    Ok(amount)
}

/// Makes sure that a pact, its programs and the contract stay on the ledger for `ledgers` more.
pub fn keep_alive(env: &Env, id: u64, ledgers: u32) -> Result<(), Error> {
    let terms = load(env, id)?.terms;
    let ledgers = ledgers.min(env.storage().max_ttl());
    let storage = env.storage().persistent();
    for key in [Key::Pact(id), Key::Program(terms.original), Key::Program(terms.rewrite)] {
        storage.extend_ttl(&key, ledgers, ledgers);
    }
    env.storage().instance().extend_ttl(ledgers, ledgers);
    Ok(())
}
