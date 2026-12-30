//! Storms: long random series of calls, sensible or absurd, by people who are honest, clumsy or liars.
//!
//! After every call the money must add up. At the end of every storm, whatever happened, ordinary calls must be
//! enough to empty the contract: no money can be stuck. And no call may ever end in anything but an answer or a
//! named refusal.

mod common;
#[path = "../../machine/tests/common/mod.rs"]
mod machine_common;

use std::collections::BTreeMap;

use common::{asm::*, claims::*, echo_with, World, AMOUNT};
use faux_jumeaux::{Error, LongStage, Stage, Status, Terms, DAY, RECORDS_PER_ENTRY};
use faux_jumeaux_machine::{slice::Sha256, Stop};
use machine_common::{rounds, Random};
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::token::StellarAssetClient;
use soroban_sdk::xdr::ToXdr;
use soroban_sdk::{Address, BytesN, String};

/// These two inputs make every program here count to a million first: too long for one transaction.
const LONG_SAME: u8 = 200;
const LONG_DIFFERENT: u8 = 201;
const INPUTS: [u8; 5] = [1, 42, LONG_SAME, LONG_DIFFERENT, 0];
const EVERYBODY: usize = 5;

/// The echo, slow on two inputs, and wrong on some.
fn echo(wrong_on: &[u8], padding: usize) -> Vec<u8> {
    let mut body = vec![
        addi(T1, 0, LONG_SAME as i32), bne(T0, T1, 2), jump(3),
        addi(T1, 0, LONG_DIFFERENT as i32), bne(T0, T1, 4),
        lui(T2, 0x10_0000), addi(T2, T2, -1), bne(T2, 0, -1),
    ];
    for &input in wrong_on {
        body.extend([addi(T1, 0, input as i32), bne(T0, T1, 2), addi(T0, 0, 7)]);
    }
    body.extend(vec![addi(0, 0, 0); padding]);
    echo_with(&body)
}

/// What a storm knows about a long claim it has made.
struct Claimed {
    number: u32,
    input: u8,
    /// What it says about both runs.
    runs: [Run; 2],
    /// The first slice it lies about, if it lies.
    lie: Option<u32>,
}

/// A contest somebody has announced.
#[derive(Clone)]
struct Contest {
    claim: usize,
    who: usize,
    slice: u32,
    proof: Vec<u8>,
    /// There is something wrong in the proof, or it is cut short.
    spoiled: bool,
}

struct Known {
    id: u64,
    terms: Terms,
    /// Position of the rewrite in `Storm::rewrites`.
    rewrite: usize,
    trials: u32,
    commitments: Vec<(usize, u8)>,
    contests: Vec<Contest>,
    claims: Vec<Claimed>,
}

struct Storm {
    world: World,
    random: Random,
    people: Vec<Address>,
    original: Vec<u8>,
    /// A true twin, then two that are not.
    rewrites: Vec<Vec<u8>>,
    pacts: Vec<Known>,
    minted: i128,
    /// How often each call was accepted, and how often it was refused.
    calls: BTreeMap<&'static str, [u32; 2]>,
    verdicts: BTreeMap<std::string::String, u32>,
}

/// Runs a call. A panic, an overflow or an exceeded budget is not an answer.
macro_rules! call {
    ($storm:expr, $name:literal, $call:expr) => {{
        let result: Result<_, Error> = match $call {
            Ok(answer) => Ok(answer.expect("an answer that can be read")),
            Err(Ok(refusal)) => Err(refusal),
            Err(Err(trouble)) => panic!("{}: {trouble:?}", $name),
        };
        $storm.calls.entry($name).or_default()[result.is_err() as usize] += 1;
        result
    }};
}

/// Refused or not, the storm goes on.
fn ignore<T>(_: Result<T, Error>) {}

impl Storm {
    fn new(seed: u64) -> Self {
        let world = World::new();
        let mut people: Vec<_> = (1..EVERYBODY).map(|_| Address::generate(&world.env)).collect();
        // Somebody the token refuses to pay: a classic account without a trustline.
        people.push(Address::from_string(&String::from_str(
            &world.env,
            "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ",
        )));
        let minter = StellarAssetClient::new(&world.env, &world.token.address);
        people[..EVERYBODY - 1].iter().for_each(|person| minter.mint(person, &(100 * AMOUNT)));
        let minted = 10 * AMOUNT + (EVERYBODY as i128 - 1) * 100 * AMOUNT;
        let original = echo(&[], 0);
        let rewrites = vec![echo(&[], 1), echo(&[42, LONG_DIFFERENT], 0), echo(&[LONG_DIFFERENT], 0)];
        world.publish(&original);
        rewrites.iter().for_each(|file| drop(world.publish(file)));
        Storm {
            world, random: Random::new(seed), people, original, rewrites, pacts: vec![], minted,
            calls: BTreeMap::new(), verdicts: BTreeMap::new(),
        }
    }

    fn person(&mut self) -> usize {
        self.random.below(EVERYBODY)
    }

    /// Once in a while, a number that makes no sense.
    fn odd(&mut self, sensible: u32) -> u32 {
        match self.random.below(60) {
            0 => u32::MAX,
            1 => 0,
            2 => self.random.next() as u32,
            _ => sensible,
        }
    }

    fn propose(&mut self) {
        let id = match self.random.below(10) {
            0 => u64::MAX,
            1 => self.pacts.last().map_or(0, |known| known.id),
            _ => self.random.next(),
        };
        let rewrite = self.random.below(self.rewrites.len());
        let (client, author) = (self.random.below(EVERYBODY - 1), self.person());
        let mut terms = self.world.terms(&self.original, &self.rewrites[rewrite]);
        terms.client = self.people[client].clone();
        terms.author = self.people[author].clone();
        terms.amount = *self.random.pick(&[1, 2, 3, 999, AMOUNT, AMOUNT, AMOUNT, 0, -1, i128::MAX, i128::MAX / 10_000]);
        let share = *self.random.pick(&[1, 3_333, 5_000, 10_000]);
        terms.hunter_share = self.odd(share);
        let window = 1 + self.random.below(900) as u32;
        terms.claim_window = self.odd(window);
        let delay = if self.random.below(12) == 0 { DAY } else { 1 + self.random.below(4) as u32 };
        terms.reveal_delay = self.odd(delay);
        let window = 160 + self.random.below(500) as u32;
        terms.trial_window = self.odd(window);
        terms.max_steps = self.odd(3_000_000);
        terms.memory_factor = self.odd(0);
        if self.random.below(4) != 0 {
            terms.bond = *self.random.pick(&[2, 3, 1_001, AMOUNT, AMOUNT, 1, -5, i128::MAX]);
            let window = delay + 24 + self.random.below(300) as u32;
            terms.contest_window = self.odd(window);
        }
        // More than anybody has: the token itself refuses, and that is not a refusal of ours.
        if terms.amount > 10 * AMOUNT && terms.amount <= i128::MAX / 10_000 {
            return;
        }
        if call!(self, "propose", self.world.contract.try_propose(&id, &terms)).is_ok() {
            let known = Known { id, terms, rewrite, trials: 0, commitments: vec![], contests: vec![], claims: vec![] };
            self.pacts.push(known);
            if self.random.below(4) != 0 {
                ignore(call!(self, "accept", self.world.contract.try_accept(&id)));
            }
        }
    }

    fn commitment(&self, pact: usize, (who, input): (usize, u8)) -> BytesN<32> {
        self.world.commitment(self.pacts[pact].id, &self.people[who], &[input])
    }

    /// A commitment made before, most of the time.
    fn committed(&mut self, pact: usize) -> (usize, u8) {
        let known = &mut self.pacts[pact].commitments;
        if known.is_empty() || self.random.below(12) == 0 {
            return (self.random.below(EVERYBODY), *self.random.pick(&INPUTS));
        }
        known[self.random.below(known.len())]
    }

    /// The contract forgets a commitment once it has been opened.
    fn opened(&mut self, pact: usize, sealed: (usize, u8)) {
        self.pacts[pact].commitments.retain(|&other| other != sealed);
    }

    fn claim_in_one_go(&mut self, pact: usize) {
        let (who, input) = self.committed(pact);
        let (id, hunter) = (self.pacts[pact].id, self.people[who].clone());
        let report = call!(
            self, "reveal",
            self.world.contract.try_reveal(&id, &hunter, &self.world.salt(), &self.world.bytes(&[input]))
        );
        if let Ok(report) = report {
            self.opened(pact, (who, input));
            assert_eq!(report.difference, self.differs(pact, input), "input {input}");
            *self.verdicts.entry(format!("{:?}", report.verdict)).or_default() += 1;
        }
    }

    fn differs(&self, pact: usize, input: u8) -> bool {
        match self.pacts[pact].rewrite {
            0 => false,
            1 => input == 42 || input == LONG_DIFFERENT,
            _ => input == LONG_DIFFERENT,
        }
    }

    fn open_trial(&mut self, pact: usize) {
        let (who, input) = self.committed(pact);
        let (id, hunter) = (self.pacts[pact].id, self.people[who].clone());
        let opened = call!(
            self, "trial_open",
            self.world.contract.try_trial_open(&id, &hunter, &self.world.salt(), &self.world.bytes(&[input]))
        );
        if let Ok(number) = opened {
            self.opened(pact, (who, input));
            self.pacts[pact].trials = number;
        }
    }

    fn step_trial(&mut self, pact: usize) {
        let number = 1 + self.random.below(self.pacts[pact].trials as usize + 1) as u32;
        let steps = *self.random.pick(&[1, 1_000, 1_000_000, 1_100_000, 1_100_000, 0]);
        let id = self.pacts[pact].id;
        if let Ok(trial) = call!(self, "trial_step", self.world.contract.try_trial_step(&id, &number, &steps)) {
            if let Stage::Ruled(report) = trial.stage {
                *self.verdicts.entry(format!("{:?}, in a trial", report.verdict)).or_default() += 1;
            }
        }
    }

    /// Both runs, or a lie about them that ends in a difference.
    fn runs(&mut self, pact: usize, input: u8) -> ([Run; 2], Option<u32>) {
        let files = [&self.original, &self.rewrites[self.pacts[pact].rewrite]];
        let mut runs = files.map(|file| run(file, &[input], usize::MAX));
        if self.differs(pact, input) && self.random.below(3) != 0 {
            return (runs, None);
        }
        let side = self.random.below(2);
        let first = self.random.below(runs[side].list.len());
        for hash in &mut runs[side].list[first..] {
            *hash = [self.random.next() as u8; 32];
        }
        match self.random.below(3) {
            0 if side == 1 => runs[1].ending.checkpoint.stop = Stop::BadAccess,
            _ => runs[side].ending.checkpoint.state.registers[A0 as usize] ^= 1,
        }
        *runs[side].list.last_mut().unwrap() = runs[side].ending.hash(&Sha);
        let before = if side == 1 { runs[0].list.len() } else { 0 };
        (runs, Some((before + first) as u32))
    }

    fn open_long(&mut self, pact: usize) {
        let (who, input) = self.committed(pact);
        let (id, hunter) = (self.pacts[pact].id, self.people[who].clone());
        // Whoever cannot pay the bond is refused by the token, not by us.
        if self.world.token.try_balance(&hunter).map_or(true, |balance| balance.unwrap() < self.pacts[pact].terms.bond) {
            return;
        }
        let (runs, lie) = self.runs(pact, input);
        let slices = [0, 1].map(|side| runs[side].list.len() as u32);
        let [original, rewrite] = [self.odd(slices[0]), self.odd(slices[1])];
        let opened = call!(
            self, "long_open",
            self.world.contract.try_long_open(
                &id, &hunter, &self.world.salt(), &self.world.bytes(&[input]), &original, &rewrite
            )
        );
        if let Ok(number) = opened {
            self.opened(pact, (who, input));
            self.pacts[pact].trials = number;
            self.pacts[pact].claims.push(Claimed { number, input, runs, lie });
            if self.random.below(3) != 0 {
                self.feed_long(pact, self.pacts[pact].claims.len() - 1);
            }
        }
    }

    /// One of the long claims of a pact.
    fn any_claim(&mut self, pact: usize) -> Option<usize> {
        let count = self.pacts[pact].claims.len();
        (count > 0).then(|| self.random.below(count))
    }

    fn feed_long(&mut self, pact: usize, claim: usize) {
        let clumsy = self.random.below(10) == 0;
        let id = self.pacts[pact].id;
        let Claimed { number, runs, .. } = &self.pacts[pact].claims[claim];
        let mut list = [&runs[0].list[..], &runs[1].list[..]].concat();
        if clumsy {
            list.pop();
        }
        assert!(list.len() <= RECORDS_PER_ENTRY as usize);
        let (number, list) = (*number, self.world.bytes(&list.concat()));
        ignore(call!(self, "long_list", self.world.contract.try_long_list(&id, &number, &list)));
        let [mut original, rewrite] = [0, 1].map(|side| runs[side].ending.to_bytes());
        if clumsy {
            let at = self.random.below(original.len());
            original[at] ^= 1 << self.random.below(8);
        }
        let [original, rewrite] = [original, rewrite].map(|bytes| self.world.bytes(&bytes));
        let answered = call!(self, "long_answer", self.world.contract.try_long_answer(&id, &number, &original, &rewrite));
        if let Ok(report) = answered {
            *self.verdicts.entry(format!("{:?}, in a long claim", report.verdict)).or_default() += 1;
        }
    }

    fn contest_commitment(&self, id: u64, claim: u32, Contest { who, slice, proof, .. }: &Contest) -> BytesN<32> {
        let env = &self.world.env;
        let mut preimage = self.world.bytes(b"faux-jumeaux/contest/1");
        preimage.append(&self.world.contract.address.clone().to_xdr(env));
        preimage.extend_from_array(&id.to_be_bytes());
        preimage.extend_from_array(&claim.to_be_bytes());
        preimage.append(&self.people[*who].clone().to_xdr(env));
        preimage.extend_from_array(&[7; 32]);
        preimage.extend_from_array(&slice.to_be_bytes());
        preimage.extend_from_array(&Sha.sha256(proof));
        env.crypto().sha256(&preimage).into()
    }

    fn announce_contest(&mut self, pact: usize, claim: usize) {
        let who = self.person();
        let Known { id, claims, rewrite, .. } = &self.pacts[pact];
        let Claimed { number, input, runs, lie } = &claims[claim];
        let (id, number, originals) = (*id, *number, runs[0].list.len());
        let slice = match lie {
            Some(slice) if self.random.below(2) == 0 => *slice,
            _ => self.random.below(originals + runs[1].list.len() + 1) as u32,
        };
        let mut proof = match (slice as usize).checked_sub(originals) {
            None => prove(&self.original, &[*input], slice as usize),
            Some(slice) => prove(&self.rewrites[*rewrite], &[*input], slice.min(runs[1].list.len() - 1)),
        };
        // A proof with something wrong in it, or cut short, must never pass for a contradiction.
        let spoiled = self.random.below(3) == 0;
        if spoiled {
            self.spoil(&mut proof);
        }
        let contest = Contest { claim, who, slice, proof, spoiled };
        let commitment = self.contest_commitment(id, number, &contest);
        if call!(self, "contest_commit", self.world.contract.try_contest_commit(&id, &number, &commitment)).is_ok() {
            self.pacts[pact].contests.push(contest);
            if self.random.below(3) != 0 {
                self.world.wait(self.pacts[pact].terms.reveal_delay);
                self.contest(pact);
            }
        }
    }

    fn spoil(&mut self, proof: &mut Vec<u8>) {
        let place = self.random.below(proof.len());
        match self.random.below(3) {
            0 => proof.truncate(place),
            1 => proof.push(0),
            _ => proof[place] ^= 1 << self.random.below(8),
        }
    }

    fn contest(&mut self, pact: usize) {
        if self.pacts[pact].contests.is_empty() {
            return;
        }
        let at = self.random.below(self.pacts[pact].contests.len());
        let Contest { claim, who, slice, mut proof, spoiled } = self.pacts[pact].contests[at].clone();
        let Known { id, claims, .. } = &self.pacts[pact];
        let (id, number, lie) = (*id, claims[claim].number, claims[claim].lie);
        // Sometimes, not the proof that was announced.
        let other = self.random.below(6) == 0;
        if other {
            self.spoil(&mut proof);
        }
        let proof = self.world.bytes(&proof);
        let challenger = self.people[who].clone();
        let result = call!(
            self, "contest",
            self.world.contract.try_contest(&id, &number, &challenger, &self.world.salt(), &slice, &proof)
        );
        if let Ok(was_false) = result {
            assert!(!other, "another proof than the one announced");
            self.pacts[pact].contests.swap_remove(at);
            // Whoever replays the first false slice wins; nobody wins against the truth.
            assert!(!was_false || lie.is_some(), "an honest claim was refuted, spoiled proof: {spoiled}");
            assert!(was_false || lie != Some(slice), "a lie went through, spoiled proof: {spoiled}");
            let what = if was_false { "a lie was found" } else { "a contest failed" };
            *self.verdicts.entry(what.into()).or_default() += 1;
        }
    }

    fn end_long(&mut self, pact: usize, claim: usize) {
        let (id, number) = (self.pacts[pact].id, self.pacts[pact].claims[claim].number);
        if self.random.below(3) == 0 {
            ignore(call!(self, "long_withdraw", self.world.contract.try_long_withdraw(&id, &number)));
        } else {
            ignore(call!(self, "long_settle", self.world.contract.try_long_settle(&id, &number)));
        }
    }

    fn wait(&mut self) {
        let ledgers = *self.random.pick(&[1, 1, 1, 2, 2, 3, 3, 5, 5, 20, 20, 100, 700]);
        self.world.wait(ledgers);
    }

    fn one_call(&mut self) {
        if self.pacts.is_empty() || self.random.below(16) == 0 {
            return self.propose();
        }
        // The last pacts more often than the others.
        let count = self.pacts.len();
        let recent = count.min(1 + self.random.below(4));
        let pact = count - 1 - self.random.below(recent);
        let id = self.pacts[pact].id;
        let claim = self.any_claim(pact);
        match (self.random.below(21), claim) {
            (0 | 1, _) => self.wait(),
            (2, _) => ignore(call!(self, "accept", self.world.contract.try_accept(&id))),
            (3, _) if self.random.below(4) == 0 => ignore(call!(self, "cancel", self.world.contract.try_cancel(&id))),
            (4..=7, _) => {
                let sealed = (self.person(), *self.random.pick(&INPUTS));
                let commitment = self.commitment(pact, sealed);
                if call!(self, "commit", self.world.contract.try_commit(&id, &commitment)).is_ok() {
                    self.pacts[pact].commitments.push(sealed);
                }
                self.world.wait(self.pacts[pact].terms.reveal_delay);
            }
            (8, _) => self.claim_in_one_go(pact),
            (9, _) => self.open_trial(pact),
            (10 | 11, _) if self.pacts[pact].trials > 0 => (0..3).for_each(|_| self.step_trial(pact)),
            (12 | 13, _) => self.open_long(pact),
            (14, Some(claim)) => self.feed_long(pact, claim),
            (15, Some(claim)) => self.announce_contest(pact, claim),
            (16, _) => self.contest(pact),
            (17, Some(claim)) => self.end_long(pact, claim),
            (18, _) => ignore(call!(self, "settle", self.world.contract.try_settle(&id))),
            (19, _) => ignore(call!(self, "release", self.world.contract.try_release(&id))),
            (0..=17, _) => self.open_long(pact),
            _ => {
                let ledgers = self.odd(100);
                ignore(call!(self, "keep_alive", self.world.contract.try_keep_alive(&id, &ledgers)));
            }
        }
    }

    fn balance(&self, who: &Address) -> i128 {
        // An account without a trustline has nothing.
        self.world.token.try_balance(who).map_or(0, |balance| balance.unwrap())
    }

    /// The contract holds exactly what it owes: prizes, bonds and what could not be delivered.
    fn check_money(&self) {
        let World { contract, token, client, .. } = &self.world;
        let mut owed: i128 = self.people.iter().map(|who| contract.credit(&token.address, who)).sum();
        for known in &self.pacts {
            let pact = contract.pact(&known.id);
            assert_eq!(pact.terms, known.terms, "the terms never change");
            let is_unpaid = matches!(pact.status, Status::Proposed | Status::Open | Status::Found(_));
            if is_unpaid {
                owed += known.terms.amount;
            }
            let mut answered = 0;
            for claim in &known.claims {
                let stage = contract.long_claim(&known.id, &claim.number).stage;
                if matches!(stage, LongStage::Listing | LongStage::Answered(..)) {
                    owed += known.terms.bond;
                }
                // Half of the bond of a liar waits for whoever gets the money.
                if is_unpaid && matches!(stage, LongStage::Refuted(_)) {
                    owed += known.terms.bond - known.terms.bond / 2;
                }
                answered += matches!(stage, LongStage::Answered(..)) as u32;
                assert!(claim.lie.is_some() || !matches!(stage, LongStage::Refuted(_)));
                // Only a lie nobody contested can take the money of a true twin.
                let lied = |claim: &Claimed| {
                    claim.lie.is_some() && matches!(contract.long_claim(&known.id, &claim.number).stage, LongStage::Upheld(_))
                };
                if known.rewrite == 0 && matches!(pact.status, Status::Paid | Status::Found(_)) {
                    assert!(known.claims.iter().any(lied));
                }
            }
            assert_eq!(pact.trials.answered, answered);
            assert!(answered == 0 || pact.status != Status::Released, "the author was paid before a claim was settled");
            if known.rewrite == 0 && known.claims.is_empty() {
                assert!(!matches!(pact.status, Status::Paid | Status::Found(_)));
            }
        }
        assert_eq!(self.balance(&contract.address), owed, "the contract holds what it owes");
        let held: i128 = self.people.iter().chain([client, &contract.address]).map(|who| self.balance(who)).sum();
        assert_eq!(held, self.minted, "money neither appears nor disappears");
    }

    /// Time passes, and everybody asks for what is theirs.
    fn calm(&mut self) {
        self.world.wait(4 * DAY);
        for pact in 0..self.pacts.len() {
            let id = self.pacts[pact].id;
            ignore(call!(self, "cancel", self.world.contract.try_cancel(&id)));
            for claim in 0..self.pacts[pact].claims.len() {
                let number = self.pacts[pact].claims[claim].number;
                ignore(call!(self, "long_withdraw", self.world.contract.try_long_withdraw(&id, &number)));
                ignore(call!(self, "long_settle", self.world.contract.try_long_settle(&id, &number)));
            }
            ignore(call!(self, "settle", self.world.contract.try_settle(&id)));
            ignore(call!(self, "release", self.world.contract.try_release(&id)));
            self.check_money();
        }
        let (token, client) = (self.world.token.address.clone(), self.world.client.clone());
        for person in self.people.clone() {
            ignore(call!(self, "withdraw", self.world.contract.try_withdraw(&token, &person, &client)));
        }
        self.check_money();
        assert_eq!(self.balance(&self.world.contract.address), 0, "no money is stuck");
    }
}

#[test]
fn the_money_adds_up_in_any_storm() {
    let mut calls: BTreeMap<&str, [u32; 2]> = BTreeMap::new();
    let mut verdicts: BTreeMap<std::string::String, u32> = BTreeMap::new();
    for seed in 0..rounds(40) as u64 {
        let mut storm = Storm::new(seed);
        storm.world.env.ledger().with_mut(|ledger| ledger.max_entry_ttl = 6_312_000);
        for _ in 0..120 {
            storm.one_call();
            storm.check_money();
        }
        storm.calm();
        for (name, [accepted, refused]) in storm.calls {
            let sum = calls.entry(name).or_default();
            *sum = [sum[0] + accepted, sum[1] + refused];
        }
        storm.verdicts.into_iter().for_each(|(name, count)| *verdicts.entry(name).or_default() += count);
    }
    println!("accepted and refused: {calls:?}\n{verdicts:?}");
    for (name, [accepted, _]) in calls {
        assert!(accepted > 0, "no storm got {name} accepted");
    }
}
