//! Long claims: duels far too long to be judged step by step, a billion steps and more.
//!
//! The hunter runs both programs at home, deposits a bond, shows the input, and lists one fingerprint of
//! the whole machine after each slice of both runs (see [`faux_jumeaux_machine::slice`]). The contract
//! works out where both runs start, checks that the list ends with the answers the hunter shows, and
//! rules on those. Then it waits. Anybody who computes the same runs and finds a fingerprint that is not
//! the same points at the first one: the contract replays this single slice, in one transaction, and if
//! the list is false the claim is over and the bond is shared out.
//!
//! # Why a false claim does not pay
//!
//! - *A slice too heavy to be replayed* cannot exist: the machine decides where the cuts are.
//! - *A false original* is contested like a false rewrite. So is a run that stops too early, or too late:
//!   how the program stopped is part of the fingerprint.
//! - *A contest that hides something* is refused, and changes nothing: the page it hides has a name.
//! - *A contest that fails* does not delay the claim, nor shorten the time left for others.
//! - *Contesting oneself* to save the bond saves half of it. The other half stays in the pact, for whoever
//!   gets its money in the end. An author who lied to take the prize back from a finder leaves it to that
//!   finder.
//! - *Copying a contest* does not work: it is announced first, like a claim, and the announcement covers
//!   the proof. Whoever sees one on its way is too late to announce it.
//! - *Data that disappears* never leads to a payment. The list is kept longer than it can be contested.
//!
//! What remains is that somebody has to look. The author of the rewrite has every reason to: it is their
//! money. So does a hunter who found a difference while an older claim was running, because an author could
//! lie in that one to take the prize back. Looking has to be done in time: once the contests are over, a
//! lie stands, even if somebody shows a true difference before it is settled.

use faux_jumeaux_machine::slice::{
    replay, rule_on_endings, starting_hash, BadProof, Checkpoint, Ending, Hash, Proof, Sha256, Shown,
    CHECKPOINT_LEN, ENDING_LEN, SLICE_PAGES,
};
use faux_jumeaux_machine::{MAX_OUTPUT, PAGE_SIZE};
use soroban_sdk::{xdr::ToXdr, Address, Bytes, BytesN, Env};

use crate::arena::with_arena;
use crate::events::{LongAnswered, LongOpened, SliceReplayed};
use crate::types::{Answer, Key, LongClaim, LongStage, Pact, Report, Status, Terms};
use crate::{
    claims, pacts, programs, Error, COMMITMENT_LIFE, CONTEST_DOMAIN, DAY, MAX_SLICES, RECORDS_PER_ENTRY,
    REVEAL_GRACE, SETTLE_GRACE,
};

/// Length of a fingerprint.
const RECORD: u32 = 32;

/// The network computes the fingerprints.
struct Network<'e>(&'e Env);

impl Sha256 for Network<'_> {
    fn sha256(&self, bytes: &[u8]) -> Hash {
        self.0.crypto().sha256(&Bytes::from_slice(self.0, bytes)).to_array()
    }
}

impl LongClaim {
    fn slices(&self) -> u32 {
        self.original_slices + self.rewrite_slices
    }
}

/// Ledgers between the opening of a long claim, or of a trial, and the moment when nobody has to wait for
/// it any more.
pub fn longest_life(terms: &Terms) -> u32 {
    match terms.contest_window {
        0 => terms.trial_window,
        window => terms.trial_window + window + terms.reveal_delay + REVEAL_GRACE + SETTLE_GRACE,
    }
}

pub fn load(env: &Env, pact: u64, number: u32) -> Result<LongClaim, Error> {
    env.storage().persistent().get(&Key::Long(pact, number)).ok_or(Error::LongClaimNotFound)
}

fn save(env: &Env, pact: u64, number: u32, claim: &LongClaim) {
    env.storage().persistent().set(&Key::Long(pact, number), claim);
}

/// Stores what everybody must be able to read until the end of the contests.
fn publish(env: &Env, key: &Key, bytes: &Bytes, life: u32) {
    let storage = env.storage().temporary();
    storage.set(key, bytes);
    storage.extend_ttl(key, life, life);
}

pub fn open(
    env: &Env,
    id: u64,
    hunter: Address,
    salt: BytesN<32>,
    input: Bytes,
    (original_slices, rewrite_slices): (u32, u32),
) -> Result<u32, Error> {
    hunter.require_auth();
    let mut pact = pacts::load_open(env, id)?;
    if pact.terms.contest_window == 0 {
        return Err(Error::NoLongClaims);
    }
    let slices = original_slices.saturating_add(rewrite_slices);
    if original_slices == 0 || rewrite_slices == 0 || slices > MAX_SLICES {
        return Err(Error::BadSliceCount);
    }
    claims::use_commitment(env, id, &pact, &hunter, &salt, &input)?;
    pacts::collect(env, &pact.terms.token, &hunter, pact.terms.bond)?;

    let now = env.ledger().sequence();
    let expires = now + longest_life(&pact.terms);
    let (number, waits_until) = pact.trials.open(now, expires);
    pacts::save(env, id, &pact);

    let (original_start, rewrite_start) = with_arena(|arena| {
        let memory = &mut arena.memory;
        let mut start = |program| {
            let image = programs::load(env, program, memory)?;
            let hash = starting_hash(&Network(env), &image, memory);
            memory.unload(&image);
            Ok(BytesN::from_array(env, &hash))
        };
        Ok((start(&pact.terms.original)?, start(&pact.terms.rewrite)?))
    })?;

    let hash: BytesN<32> = env.crypto().sha256(&input).into();
    let life = expires - now + DAY;
    publish(env, &Key::LongInput(id, number), &input, life);
    let claim = LongClaim {
        hunter: hunter.clone(),
        input: hash.clone(),
        original_slices,
        rewrite_slices,
        original_start,
        rewrite_start,
        listed: 0,
        list_until: now + pact.terms.trial_window,
        waits_until,
        expires,
        stage: LongStage::Listing,
    };
    save(env, id, number, &claim);
    let life = life.min(env.storage().max_ttl());
    env.storage().persistent().extend_ttl(&Key::Long(id, number), life, life);
    LongOpened { pact: id, claim: number, hunter, input: hash, slices }.publish(env);
    Ok(number)
}

/// Loads a claim whose hunter is still sending the list, and checks that this is the hunter.
fn load_listing(env: &Env, id: u64, number: u32) -> Result<LongClaim, Error> {
    let claim = load(env, id, number)?;
    claim.hunter.require_auth();
    if claim.stage != LongStage::Listing {
        return Err(Error::WrongStage);
    }
    if env.ledger().sequence() > claim.list_until {
        return Err(Error::ListTooLate);
    }
    Ok(claim)
}

pub fn list(env: &Env, id: u64, number: u32, records: Bytes) -> Result<u32, Error> {
    let mut claim = load_listing(env, id, number)?;
    let expected = (claim.slices() - claim.listed).min(RECORDS_PER_ENTRY);
    if expected == 0 || records.len() != expected * RECORD {
        return Err(Error::BadList);
    }
    let life = claim.expires - env.ledger().sequence() + DAY;
    publish(env, &Key::LongList(id, number, claim.listed / RECORDS_PER_ENTRY), &records, life);
    claim.listed += expected;
    save(env, id, number, &claim);
    Ok(claim.listed)
}

/// The fingerprint a slice is said to end with.
fn record(env: &Env, id: u64, number: u32, slice: u32) -> Result<Hash, Error> {
    let key = Key::LongList(id, number, slice / RECORDS_PER_ENTRY);
    let records: Bytes = env.storage().temporary().get(&key).ok_or(Error::BadList)?;
    read(&records, slice % RECORDS_PER_ENTRY * RECORD).ok_or(Error::BadList)
}

/// Copies `N` bytes out, if they are there.
fn read<const N: usize>(bytes: &Bytes, at: u32) -> Option<[u8; N]> {
    let end = at.checked_add(N as u32).filter(|end| *end <= bytes.len())?;
    let mut copy = [0; N];
    bytes.slice(at..end).copy_into_slice(&mut copy);
    Some(copy)
}

pub fn answer(
    env: &Env,
    id: u64,
    number: u32,
    original: Bytes,
    rewrite: Bytes,
) -> Result<Report, Error> {
    let mut claim = load_listing(env, id, number)?;
    if claim.listed != claim.slices() {
        return Err(Error::ListIncomplete);
    }
    let ending = |bytes: &Bytes, last_slice: u32| {
        let bytes: [u8; ENDING_LEN] = read(bytes, 0).ok_or(Error::WrongEnding)?;
        let ending = Ending::from_bytes(&bytes).ok_or(Error::WrongEnding)?;
        if ending.hash(&Network(env)) != record(env, id, number, last_slice)? {
            return Err(Error::WrongEnding);
        }
        Ok(ending)
    };
    let original = ending(&original, claim.original_slices - 1)?;
    let rewrite = ending(&rewrite, claim.slices() - 1)?;

    let mut pact = pacts::load_unpaid(env, id)?;
    let terms = &pact.terms;
    let verdict = rule_on_endings(&original, &rewrite, terms.max_steps, terms.memory_factor)
        .ok_or(Error::RunNotFinished)?;
    if !verdict.is_difference() {
        return Err(Error::NoDifference);
    }
    let answer = |ending: &Ending| Answer {
        steps: ending.checkpoint.state.steps,
        pages: ending.checkpoint.written,
        exit_code: ending.checkpoint.state.exit_code(),
        output_len: ending.checkpoint.state.output_len,
        output: BytesN::from_array(env, &ending.output(&Network(env))),
    };
    let report = Report {
        verdict: verdict.into(),
        difference: true,
        input: claim.input.clone(),
        original: answer(&original),
        rewrite: answer(&rewrite),
        first_difference: None,
    };
    let contest_until = env.ledger().sequence() + terms.contest_window;
    claim.stage = LongStage::Answered(report.clone(), contest_until);
    save(env, id, number, &claim);
    pact.trials.answered += 1;
    pacts::save(env, id, &pact);
    LongAnswered { pact: id, claim: number, report: report.clone(), contest_until }.publish(env);
    Ok(report)
}

/// Loads a claim that waits for contests. Also returns its report, and the last ledger to announce one.
fn load_answered(env: &Env, id: u64, number: u32) -> Result<(LongClaim, Report, u32), Error> {
    let claim = load(env, id, number)?;
    match claim.stage.clone() {
        LongStage::Answered(report, contest_until) => Ok((claim, report, contest_until)),
        _ => Err(Error::WrongStage),
    }
}

/// Last ledger at which a contest announced in time can be shown.
fn proof_until(terms: &Terms, contest_until: u32) -> u32 {
    contest_until + terms.reveal_delay + REVEAL_GRACE
}

pub fn announce_contest(env: &Env, id: u64, number: u32, commitment: BytesN<32>) -> Result<(), Error> {
    let (_, _, contest_until) = load_answered(env, id, number)?;
    let terms = pacts::load(env, id)?.terms;
    let now = env.ledger().sequence();
    if now > contest_until {
        return Err(Error::ContestTooLate);
    }
    let key = Key::Contest(id, number, commitment);
    let storage = env.storage().temporary();
    if storage.has(&key) {
        return Err(Error::AlreadyCommitted);
    }
    storage.set(&key, &now);
    let life = terms.reveal_delay + COMMITMENT_LIFE;
    storage.extend_ttl(&key, life, life);
    Ok(())
}

/// The commitment for a contest:
/// `sha256(domain | contract | pact | claim | challenger | salt | slice | sha256(proof))`, addresses in XDR
/// and numbers big-endian.
fn commitment(
    env: &Env,
    (id, number): (u64, u32),
    challenger: &Address,
    salt: &BytesN<32>,
    slice: u32,
    proof: &Bytes,
) -> BytesN<32> {
    let mut preimage = Bytes::from_slice(env, CONTEST_DOMAIN);
    preimage.append(&env.current_contract_address().to_xdr(env));
    preimage.extend_from_array(&id.to_be_bytes());
    preimage.extend_from_array(&number.to_be_bytes());
    preimage.append(&challenger.to_xdr(env));
    preimage.append(salt.as_ref());
    preimage.extend_from_array(&slice.to_be_bytes());
    preimage.append(BytesN::from(env.crypto().sha256(proof)).as_ref());
    env.crypto().sha256(&preimage).into()
}

/// Replays a slice. Returns whether the list was false.
pub fn contest(
    env: &Env,
    id: u64,
    number: u32,
    challenger: Address,
    salt: BytesN<32>,
    slice: u32,
    proof: Bytes,
) -> Result<bool, Error> {
    let (mut claim, _, contest_until) = load_answered(env, id, number)?;
    let mut pact = pacts::load(env, id)?;
    let key = Key::Contest(id, number, commitment(env, (id, number), &challenger, &salt, slice, &proof));
    let announced_at: u32 = env.storage().temporary().get(&key).ok_or(Error::NoSuchCommitment)?;
    let now = env.ledger().sequence();
    if now < announced_at + pact.terms.reveal_delay {
        return Err(Error::RevealTooEarly);
    }
    if now > proof_until(&pact.terms, contest_until) {
        return Err(Error::ContestTooLate);
    }
    if slice >= claim.slices() {
        return Err(Error::BadSliceCount);
    }

    let real_end = replay_slice(env, id, number, &claim, &pact, slice, &proof)?;
    let was_false = real_end != record(env, id, number, slice)?;
    env.storage().temporary().remove(&key);
    SliceReplayed { pact: id, claim: number, challenger: challenger.clone(), slice, was_false }.publish(env);
    if was_false {
        claim.stage = LongStage::Refuted(slice);
        save(env, id, number, &claim);
        pact.trials.close_answered(now, claim.expires);
        let reward = pact.terms.bond / 2;
        let rest = pact.terms.bond - reward;
        let is_paid = pact.status == Status::Paid;
        if !is_paid {
            pact.forfeited += rest;
        }
        pacts::save(env, id, &pact);
        let Terms { token, author, .. } = &pact.terms;
        pacts::pay(env, id, token, &challenger, reward);
        // Somebody was paid already, before this claim could do any harm: there is nothing to add this to.
        if is_paid {
            pacts::pay(env, id, token, author, rest);
        }
    }
    Ok(was_false)
}

/// A proof, taken apart from its beginning.
struct Parts(Bytes);

impl Parts {
    fn take(&mut self, length: usize) -> Result<Bytes, Error> {
        let length = length as u32;
        if length > self.0.len() {
            return Err(Error::BadProof);
        }
        let taken = self.0.slice(..length);
        self.0 = self.0.slice(length..);
        Ok(taken)
    }
}

fn replay_slice(
    env: &Env,
    id: u64,
    number: u32,
    claim: &LongClaim,
    pact: &Pact,
    slice: u32,
    proof: &Bytes,
) -> Result<Hash, Error> {
    let is_original = slice < claim.original_slices;
    let program = if is_original { &pact.terms.original } else { &pact.terms.rewrite };
    let starts_from = match slice {
        0 => claim.original_start.to_array(),
        _ if slice == claim.original_slices => claim.rewrite_start.to_array(),
        _ => record(env, id, number, slice - 1)?,
    };
    let input: Bytes = env.storage().temporary().get(&Key::LongInput(id, number)).ok_or(Error::BadList)?;

    // The layout is the one of `Tracer::prove`.
    let mut proof = Parts(proof.clone());
    let from: [u8; CHECKPOINT_LEN] = read(&proof.take(CHECKPOINT_LEN)?, 0).ok_or(Error::BadProof)?;
    let from = Checkpoint::from_bytes(&from).ok_or(Error::BadProof)?;
    let output_len = from.state.output_len as usize;
    if output_len > MAX_OUTPUT {
        return Err(Error::BadProof);
    }
    with_arena(|arena| {
        let memory = &mut arena.memory;
        let image = programs::load_code(env, program, memory)?;
        let input = programs::load_input(&input, &mut arena.input)?;

        if from.output_end() > 0 {
            let end = proof.take(from.output_end())?;
            end.copy_into_slice(&mut memory.output_mut()[output_len - from.output_end()..output_len]);
        }
        let count = u16::from_le_bytes(read(&proof.take(2)?, 0).ok_or(Error::BadProof)?) as usize;
        if count > SLICE_PAGES {
            return Err(Error::BadProof);
        }
        let list = proof.take(2 * count)?;
        let mut shown = [Shown::new(0, false, true); SLICE_PAGES];
        for (i, page) in shown[..count].iter_mut().enumerate() {
            *page = Shown::from_bytes(read(&list, 2 * i as u32).ok_or(Error::BadProof)?);
        }
        let shown = &shown[..count];
        for page in shown.iter().filter(|page| !page.blank()) {
            proof.take(PAGE_SIZE)?.copy_into_slice(memory.page_mut(page.page()));
        }
        let Parts(siblings) = proof;
        let space = arena.siblings.get_mut(..siblings.len() as usize).ok_or(Error::BadProof)?;
        if !space.is_empty() {
            siblings.copy_into_slice(space);
        }
        replay(&Network(env), memory, &image, input, Proof { from: &from, shown, siblings: space }, &starts_from)
            .map_err(|problem| match problem {
                BadProof::Malformed => Error::BadProof,
                BadProof::WrongStart => Error::WrongStart,
                BadProof::PageMissing => Error::PageMissing,
            })
    })
}

/// Ends a long claim nobody proved wrong in time: the bond goes back, and the difference is paid for like
/// any other, unless somebody was paid first.
pub fn settle(env: &Env, id: u64, number: u32) -> Result<(), Error> {
    let (mut claim, report, contest_until) = load_answered(env, id, number)?;
    let mut pact = pacts::load(env, id)?;
    let now = env.ledger().sequence();
    if now <= proof_until(&pact.terms, contest_until) {
        return Err(Error::TooEarlyToSettle);
    }
    claim.stage = LongStage::Upheld(report.clone());
    save(env, id, number, &claim);
    pact.trials.close_answered(now, claim.expires);
    pacts::save(env, id, &pact);
    pacts::pay(env, id, &pact.terms.token, &claim.hunter, pact.terms.bond);
    let is_first = match &pact.status {
        Status::Open => true,
        // Whoever waited long enough does not have to wait for a late settlement.
        Status::Found(winner) => number < winner.turn && now <= claim.expires,
        _ => false,
    };
    if is_first {
        claims::conclude(env, id, pact, claim.hunter, number, claim.waits_until, report);
    }
    Ok(())
}

/// Gives up a long claim before its list is complete, and returns the bond. Once the time to complete it
/// has passed, anybody can do this for the hunter.
pub fn withdraw(env: &Env, id: u64, number: u32) -> Result<(), Error> {
    let mut claim = load(env, id, number)?;
    let now = env.ledger().sequence();
    if now <= claim.list_until {
        claim.hunter.require_auth();
    }
    if claim.stage != LongStage::Listing {
        return Err(Error::WrongStage);
    }
    claim.stage = LongStage::Withdrawn;
    save(env, id, number, &claim);
    let mut pact = pacts::load(env, id)?;
    pact.trials.close(now, claim.expires);
    pacts::save(env, id, &pact);
    pacts::pay(env, id, &pact.terms.token, &claim.hunter, pact.terms.bond);
    Ok(())
}
