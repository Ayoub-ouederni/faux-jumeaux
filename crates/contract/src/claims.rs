//! Claims: commit first, reveal later, so that nobody can steal an input by watching the network.

use soroban_sdk::{xdr::ToXdr, Address, Bytes, BytesN, Env};

use crate::events::{ClaimCommitted, ClaimRuled, WinnerWaits};
use crate::types::{Key, Pact, Report, Status, Winner};
use crate::{pacts, programs, Error, COMMITMENT_DOMAIN, COMMITMENT_LIFE, MAX_INPUT};

/// The commitment for a claim:
/// `sha256(domain | contract | pact | hunter | salt | sha256(input))`, addresses in XDR and the pact
/// number in 8 big-endian bytes.
fn commitment(env: &Env, pact: u64, hunter: &Address, salt: &BytesN<32>, input: &Bytes) -> BytesN<32> {
    let mut preimage = Bytes::from_slice(env, COMMITMENT_DOMAIN);
    preimage.append(&env.current_contract_address().to_xdr(env));
    preimage.extend_from_array(&pact.to_be_bytes());
    preimage.append(&hunter.to_xdr(env));
    preimage.append(salt.as_ref());
    preimage.append(BytesN::from(env.crypto().sha256(input)).as_ref());
    env.crypto().sha256(&preimage).into()
}

pub fn commit(env: &Env, id: u64, commitment: BytesN<32>) -> Result<(), Error> {
    let pact = pacts::load_open(env, id)?;
    if env.ledger().sequence() > pact.claim_until {
        return Err(Error::ClaimsClosed);
    }
    let key = Key::Commitment(id, commitment.clone());
    let storage = env.storage().temporary();
    if storage.has(&key) {
        return Err(Error::AlreadyCommitted);
    }
    storage.set(&key, &env.ledger().sequence());
    let life = (pact.terms.reveal_delay + COMMITMENT_LIFE).min(env.storage().max_ttl());
    storage.extend_ttl(&key, life, life);
    ClaimCommitted { pact: id, commitment }.publish(env);
    Ok(())
}

/// Checks that this very claim was committed, long enough ago, and uses the commitment up.
pub fn use_commitment(
    env: &Env,
    id: u64,
    pact: &Pact,
    hunter: &Address,
    salt: &BytesN<32>,
    input: &Bytes,
) -> Result<(), Error> {
    if input.len() as usize > MAX_INPUT {
        return Err(Error::InputTooLong);
    }
    let key = Key::Commitment(id, commitment(env, id, hunter, salt, input));
    let storage = env.storage().temporary();
    let committed_at: u32 = storage.get(&key).ok_or(Error::NoSuchCommitment)?;
    let now = env.ledger().sequence();
    if now < committed_at + pact.terms.reveal_delay {
        return Err(Error::RevealTooEarly);
    }
    if now > pacts::reveal_until(pact) {
        return Err(Error::RevealTooLate);
    }
    storage.remove(&key);
    Ok(())
}

pub fn reveal(
    env: &Env,
    id: u64,
    hunter: Address,
    salt: BytesN<32>,
    input: Bytes,
) -> Result<Report, Error> {
    let pact = pacts::load_open(env, id)?;
    use_commitment(env, id, &pact, &hunter, &salt, &input)?;
    let terms = &pact.terms;
    let report =
        programs::compare(env, &terms.original, &terms.rewrite, &input, terms.max_steps, terms.memory_factor)?;
    // Comes after every trial opened so far.
    let turn = pact.trials.opened + 1;
    let waits_until = pact.trials.running_until(env.ledger().sequence());
    conclude(env, id, pact, hunter, turn, waits_until, report.clone());
    Ok(report)
}

/// Records a ruling and, if there is a difference, pays for it or puts the hunter in the queue.
pub fn conclude(
    env: &Env,
    id: u64,
    mut pact: Pact,
    hunter: Address,
    turn: u32,
    waits_until: u32,
    report: Report,
) {
    let difference = report.difference;
    ClaimRuled { pact: id, hunter: hunter.clone(), report }.publish(env);
    if difference {
        pact.status = Status::Found(Winner { hunter, turn, waits_until });
    }
    match pact.status.clone() {
        // The ruling of one trial can also be what an other winner was waiting for.
        Status::Found(winner) if can_settle(env, &pact, &winner) => {
            pacts::pay_hunter(env, id, pact, &winner.hunter);
        }
        Status::Found(Winner { hunter, waits_until, .. }) if difference => {
            WinnerWaits { pact: id, hunter, waits_until }.publish(env);
            pacts::save(env, id, &pact);
        }
        _ => pacts::save(env, id, &pact),
    }
}

/// Is it certain that no trial opened before the winner's can still succeed?
fn can_settle(env: &Env, pact: &Pact, winner: &Winner) -> bool {
    pact.trials.running == 0 || env.ledger().sequence() > winner.waits_until
}

/// Pays a winner who had to wait.
pub fn settle(env: &Env, id: u64) -> Result<(), Error> {
    let pact = pacts::load_unpaid(env, id)?;
    let Status::Found(winner) = pact.status.clone() else {
        return Err(Error::NothingToSettle);
    };
    if !can_settle(env, &pact, &winner) {
        return Err(Error::TooEarlyToSettle);
    }
    pacts::pay_hunter(env, id, pact, &winner.hunter);
    Ok(())
}
