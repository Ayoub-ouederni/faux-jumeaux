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
pub mod events;
mod long;
mod pacts;
mod programs;
mod trials;
mod types;

pub use error::Error;
pub use faux_jumeaux_machine::{MAX_INPUT, MAX_PROGRAM};
pub use types::{
    Answer, LongClaim, LongStage, Pact, Report, Side, Stage, Status, Terms, Trial, Trials, Verdict, Winner,
};

use soroban_sdk::{contract, contractimpl, Address, Bytes, BytesN, Env};

/// Steps both programs may use together in one transaction.
pub const STEPS_PER_TRANSACTION: u32 = 1_100_000;
/// Largest `max_steps` of a pact. The rewrite may use four times as many, which still fits in 32 bits.
pub const MAX_STEP_LIMIT: u32 = 1_000_000_000;
/// Steps of the original beyond which a trial may not have the time to end. A long claim has.
pub const LONGEST_TRIAL: u32 = 200_000_000;
pub const BASIS_POINTS: u32 = 10_000;
/// Ledgers in a day, at 5 seconds each.
pub const DAY: u32 = 17_280;
pub const MAX_CLAIM_WINDOW: u32 = 366 * DAY;
/// How long a program stays on the ledger after it was last published.
pub const PROGRAM_LIFE: u32 = 90 * DAY;
/// Ledgers left to reveal a claim that was committed at the very last moment.
pub const REVEAL_GRACE: u32 = 120;
/// Ledgers a commitment is kept, after its reveal delay.
pub const COMMITMENT_LIFE: u32 = DAY;
/// Shortest `trial_window`, for a step limit close to zero.
pub const MIN_TRIAL_WINDOW: u32 = 120;
pub const MAX_TRIAL_WINDOW: u32 = 7 * DAY;
/// A million steps of the original may mean four more of the rewrite: five transactions, one per
/// ledger. This is twice that.
pub const TRIAL_LEDGERS_PER_MILLION_STEPS: u32 = 10;
/// Shortest `contest_window`, on top of the reveal delay: two minutes. Real pacts should allow days.
pub const MIN_CONTEST_WINDOW: u32 = 24;
/// Ledgers left to settle a long claim before a winner who comes after it stops waiting.
pub const SETTLE_GRACE: u32 = DAY;
/// Longest list of a long claim, in slices of both runs.
pub const MAX_SLICES: u32 = 16_384;
/// Fingerprints per storage entry, and per call of `long_list`: 32 KB.
pub const RECORDS_PER_ENTRY: u32 = 1_024;
/// First bytes of what a commitment hashes, so that it can mean nothing else.
pub const COMMITMENT_DOMAIN: &[u8] = b"faux-jumeaux/claim/1";
pub const CONTEST_DOMAIN: &[u8] = b"faux-jumeaux/contest/1";

#[contract]
pub struct FauxJumeaux;

#[contractimpl]
impl FauxJumeaux {
    /// Stores a program and returns its name: the SHA-256 of the file. Publishing it again prolongs its
    /// life, and that of the contract.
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
        memory_factor: u32,
    ) -> Result<Report, Error> {
        programs::compare(&env, &original, &rewrite, &input, max_steps, memory_factor)
    }

    /// The client proposes a pact and hands over the amount held back.
    ///
    /// The client also chooses the number of the pact, any one that is free. A counter would force all
    /// the pacts of the world to be made one after the other.
    pub fn propose(env: Env, pact: u64, terms: Terms) -> Result<(), Error> {
        pacts::propose(&env, pact, terms)
    }

    /// The author of the rewrite agrees with the terms and both programs. The time for claims starts.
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

    /// Opens a trial for a committed input that needs more than one transaction. Returns its number.
    pub fn trial_open(
        env: Env,
        pact: u64,
        hunter: Address,
        salt: BytesN<32>,
        input: Bytes,
    ) -> Result<u32, Error> {
        trials::open(&env, pact, hunter, salt, input)
    }

    /// Runs a trial for at most about `steps` more steps: as many as fit in one transaction, which
    /// depends on the programs. Where a trial is cut never changes its verdict. The last step rules
    /// and, if no earlier trial can still succeed, pays.
    pub fn trial_step(env: Env, pact: u64, trial: u32, steps: u32) -> Result<Trial, Error> {
        trials::advance(&env, pact, trial, steps)
    }

    /// Opens a long claim for a committed input, for runs that no number of transactions could replay in
    /// full. Takes the bond. The numbers are those of the slices of the original and of the rewrite.
    pub fn long_open(
        env: Env,
        pact: u64,
        hunter: Address,
        salt: BytesN<32>,
        input: Bytes,
        original_slices: u32,
        rewrite_slices: u32,
    ) -> Result<u32, Error> {
        long::open(&env, pact, hunter, salt, input, (original_slices, rewrite_slices))
    }

    /// Sends the next fingerprints of the list, 1,024 at a time. Returns how many have arrived.
    pub fn long_list(env: Env, pact: u64, claim: u32, records: Bytes) -> Result<u32, Error> {
        long::list(&env, pact, claim, records)
    }

    /// Shows how both runs end, once the list is complete. The time for contests starts.
    pub fn long_answer(
        env: Env,
        pact: u64,
        claim: u32,
        original: Bytes,
        rewrite: Bytes,
    ) -> Result<Report, Error> {
        long::answer(&env, pact, claim, original, rewrite)
    }

    /// Announces that a slice of a long claim is false, without saying which. The commitment covers the
    /// proof, so that nobody can copy it.
    pub fn contest_commit(env: Env, pact: u64, claim: u32, commitment: BytesN<32>) -> Result<(), Error> {
        long::announce_contest(&env, pact, claim, commitment)
    }

    /// Replays one slice of a long claim from the memory pages shown. If the list is false there, the
    /// claim is over, and half of the bond goes to `challenger`. The other half is added to what this pact
    /// will pay to a hunter or, if nobody finds a difference, to the author of the rewrite. If the list is
    /// true, nothing changes. Returns whether it was false.
    pub fn contest(
        env: Env,
        pact: u64,
        claim: u32,
        challenger: Address,
        salt: BytesN<32>,
        slice: u32,
        proof: Bytes,
    ) -> Result<bool, Error> {
        long::contest(&env, pact, claim, challenger, salt, slice, proof)
    }

    /// Ends a long claim nobody proved wrong: returns the bond, and pays for the difference.
    pub fn long_settle(env: Env, pact: u64, claim: u32) -> Result<(), Error> {
        long::settle(&env, pact, claim)
    }

    /// Gives up a long claim whose list is not complete, and returns the bond.
    pub fn long_withdraw(env: Env, pact: u64, claim: u32) -> Result<(), Error> {
        long::withdraw(&env, pact, claim)
    }

    /// Pays a hunter who had to wait for earlier trials to end.
    pub fn settle(env: Env, pact: u64) -> Result<(), Error> {
        claims::settle(&env, pact)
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

    pub fn trial(env: Env, pact: u64, trial: u32) -> Result<Trial, Error> {
        trials::load(&env, pact, trial)
    }

    pub fn long_claim(env: Env, pact: u64, claim: u32) -> Result<LongClaim, Error> {
        long::load(&env, pact, claim)
    }

    pub fn has_program(env: Env, program: BytesN<32>) -> bool {
        programs::exists(&env, &program)
    }

    /// Money waiting for `withdraw`.
    pub fn credit(env: Env, token: Address, owner: Address) -> i128 {
        env.storage().persistent().get(&types::Key::Credit(token, owner)).unwrap_or(0)
    }
}
