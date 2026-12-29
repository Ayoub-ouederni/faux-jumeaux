//! # Faux Jumeaux
//!
//! A pact about a program and its rewrite. The client holds back part of the price of the rewrite.
//! Anyone who finds an input on which the two programs disagree gets a share of it; if nobody does
//! before the deadline, the author of the rewrite gets it all.
//!
//! The contract runs both programs itself, on a small RISC-V machine. No witness, no vote, no
//! administrator: nobody, including whoever deployed it, can change a verdict or touch the money.
//!
//! All dates are ledger numbers.
#![no_std]

mod arena;
mod claims;
mod error;
mod events;
mod pacts;
mod programs;
mod types;

pub use error::Error;
pub use faux_jumeaux_machine::{MAX_INPUT, MAX_PROGRAM};
pub use types::{Answer, Pact, Report, Status, Terms, Verdict};

use soroban_sdk::{contract, contractimpl, Address, Bytes, BytesN, Env};

/// Steps both programs may use together in one transaction.
pub const STEPS_PER_TRANSACTION: u32 = 1_100_000;
/// Largest `max_steps` of a pact.
pub const MAX_STEP_LIMIT: u32 = 200_000_000;
pub const BASIS_POINTS: u32 = 10_000;
/// Ledgers in a day, at 5 seconds each.
pub const DAY: u32 = 17_280;
pub const MAX_PACT_LIFE: u32 = 366 * DAY;
/// Ledgers left to reveal a claim that was committed at the very last moment.
pub const REVEAL_GRACE: u32 = 120;
/// Ledgers a commitment is kept, after its reveal delay.
pub const COMMITMENT_LIFE: u32 = DAY;
/// First bytes of what a commitment hashes, so that it can mean nothing else.
pub const COMMITMENT_DOMAIN: &[u8] = b"faux-jumeaux/claim/1";

#[contract]
pub struct FauxJumeaux;

#[contractimpl]
impl FauxJumeaux {
    /// Stores a program and returns its name: the SHA-256 of the file.
    pub fn publish(env: Env, program: Bytes) -> Result<BytesN<32>, Error> {
        programs::publish(&env, program)
    }

    /// Runs two published programs on an input and says what the contract would rule. Changes
    /// nothing, so it can be simulated for free.
    pub fn duel(
        env: Env,
        original: BytesN<32>,
        rewrite: BytesN<32>,
        input: Bytes,
        max_steps: u32,
    ) -> Result<Report, Error> {
        programs::compare(&env, &original, &rewrite, &input, max_steps)
    }

    /// The client proposes a pact and hands over the amount held back. Returns the pact's number.
    pub fn propose(env: Env, terms: Terms) -> Result<u64, Error> {
        pacts::propose(&env, terms)
    }

    /// The author of the rewrite agrees with the terms and both programs. Claims can start.
    pub fn accept(env: Env, pact: u64) -> Result<(), Error> {
        pacts::accept(&env, pact)
    }

    /// The client takes the money back. Only possible before the author accepted.
    pub fn cancel(env: Env, pact: u64) -> Result<(), Error> {
        pacts::cancel(&env, pact)
    }

    /// Announces a claim without showing it. See the README for how to compute a commitment.
    ///
    /// Needs no signature: a commitment only works for the hunter hidden inside it.
    pub fn commit(env: Env, pact: u64, commitment: BytesN<32>) -> Result<(), Error> {
        claims::commit(&env, pact, commitment)
    }

    /// Shows a committed input. The contract runs both programs and, if they disagree, pays at once.
    ///
    /// Anyone can deliver a reveal; the money only ever goes to the hunter named in the commitment.
    /// A claim that is refused still succeeds as a transaction, and its report is recorded.
    pub fn reveal(
        env: Env,
        pact: u64,
        hunter: Address,
        salt: BytesN<32>,
        input: Bytes,
    ) -> Result<Report, Error> {
        claims::reveal(&env, pact, hunter, salt, input)
    }

    /// Pays the author of the rewrite, once nobody can claim any more.
    pub fn release(env: Env, pact: u64) -> Result<(), Error> {
        pacts::release(&env, pact)
    }

    /// Collects money that could not be delivered, and sends it to `to`.
    pub fn withdraw(env: Env, token: Address, owner: Address, to: Address) -> Result<i128, Error> {
        pacts::withdraw(&env, &token, &owner, &to)
    }

    /// Extends the life of a pact, its programs and the contract on the ledger. Anyone can pay for it.
    pub fn keep_alive(env: Env, pact: u64, ledgers: u32) -> Result<(), Error> {
        pacts::keep_alive(&env, pact, ledgers)
    }

    pub fn pact(env: Env, pact: u64) -> Result<Pact, Error> {
        pacts::load(&env, pact)
    }

    pub fn has_program(env: Env, program: BytesN<32>) -> bool {
        programs::exists(&env, &program)
    }

    /// Money waiting for `withdraw`.
    pub fn credit(env: Env, token: Address, owner: Address) -> i128 {
        env.storage().persistent().get(&types::Key::Credit(token, owner)).unwrap_or(0)
    }
}
