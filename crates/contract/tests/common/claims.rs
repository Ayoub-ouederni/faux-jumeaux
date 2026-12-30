//! What a hunter and a challenger work out at home about a long run.

use super::World;
use faux_jumeaux::{Error, LongStage, Terms, RECORDS_PER_ENTRY, REVEAL_GRACE};
use faux_jumeaux_machine::slice::{Before, Ending, Hash, Sha256, Tracer, MAX_PROOF};
use faux_jumeaux_machine::{Image, Stop, HEADER_LEN};
use sha2::Digest;
use soroban_sdk::xdr::ToXdr;
use soroban_sdk::{Address, BytesN};

pub const BOND: i128 = 1_000;
pub const CONTEST: u32 = 600;

pub struct Sha;
impl Sha256 for Sha {
    fn sha256(&self, bytes: &[u8]) -> Hash {
        sha2::Sha256::digest(bytes).into()
    }
}

pub fn blank<T>() -> Box<T> {
    // SAFETY: only used for types whose documentation, or whose fields, allow all zeroes.
    unsafe { Box::<T>::new_zeroed().assume_init() }
}

/// One run, as anybody can work it out at home.
#[derive(Clone)]
pub struct Run {
    pub list: Vec<Hash>,
    pub ending: Ending,
}

pub fn run(file: &[u8], input: &[u8], most: usize) -> Run {
    let (header, body) = file.split_first_chunk::<HEADER_LEN>().unwrap();
    let image = Image::parse(header, file.len()).unwrap();
    let mut tracer = blank::<Tracer>();
    tracer.begin(&Sha, &image, body);
    let mut list = vec![];
    while tracer.ending().checkpoint.stop == Stop::Paused && list.len() < most {
        list.push(tracer.slice(&Sha, &image, input));
    }
    Run { list, ending: tracer.ending() }
}

/// What it takes to replay slice number `slice`.
pub fn prove(file: &[u8], input: &[u8], slice: usize) -> Vec<u8> {
    let (header, body) = file.split_first_chunk::<HEADER_LEN>().unwrap();
    let image = Image::parse(header, file.len()).unwrap();
    let mut tracer = blank::<Tracer>();
    tracer.begin(&Sha, &image, body);
    for _ in 0..slice {
        tracer.slice(&Sha, &image, input);
    }
    let mut proof = Box::new([0; MAX_PROOF]);
    let length = tracer.prove(&Sha, &image, input, &mut blank::<Before>(), &mut proof);
    proof[..length].to_vec()
}

pub struct Case {
    pub world: World,
    pub pact: u64,
    pub files: [Vec<u8>; 2],
    pub input: Vec<u8>,
}

impl Case {
    pub fn new(world: World, original: Vec<u8>, rewrite: Vec<u8>, input: &[u8]) -> Self {
        Self::with(world, original, rewrite, input, |_| ())
    }

    /// The same, in a pact with other terms.
    pub fn with(world: World, original: Vec<u8>, rewrite: Vec<u8>, input: &[u8], change: impl Fn(&mut Terms)) -> Self {
        let mut terms = world.terms(&original, &rewrite);
        (terms.bond, terms.contest_window) = (BOND, CONTEST);
        change(&mut terms);
        let pact = world.propose(&terms);
        world.contract.accept(&pact);
        world.give(&world.hunter, BOND);
        Case { world, pact, files: [original, rewrite], input: input.to_vec() }
    }

    pub fn runs(&self) -> [Run; 2] {
        [0, 1].map(|side| run(&self.files[side], &self.input, usize::MAX))
    }

    pub fn terms(&self) -> Terms {
        self.world.contract.pact(&self.pact).terms
    }

    pub fn open(&self, slices: [usize; 2]) -> u32 {
        self.open_as(&self.world.hunter, slices)
    }

    fn open_as(&self, hunter: &Address, slices: [usize; 2]) -> u32 {
        self.world.commit(self.pact, hunter, &self.input);
        self.world.wait(self.terms().reveal_delay);
        let (salt, input) = (self.world.salt(), self.world.bytes(&self.input));
        let [original, rewrite] = slices.map(|count| count as u32);
        self.world.contract.long_open(&self.pact, hunter, &salt, &input, &original, &rewrite)
    }

    pub fn send_list(&self, claim: u32, [original, rewrite]: &[Run; 2]) {
        let list: Vec<Hash> = original.list.iter().chain(&rewrite.list).copied().collect();
        for part in list.chunks(RECORDS_PER_ENTRY as usize) {
            self.world.contract.long_list(&self.pact, &claim, &self.world.bytes(&part.concat()));
        }
    }

    /// Makes a long claim out of these runs, true or not, up to the start of the contests.
    pub fn claim(&self, runs: &[Run; 2]) -> u32 {
        self.claim_as(&self.world.hunter, runs)
    }

    pub fn claim_as(&self, hunter: &Address, runs: &[Run; 2]) -> u32 {
        let claim = self.open_as(hunter, [runs[0].list.len(), runs[1].list.len()]);
        self.send_list(claim, runs);
        let [original, rewrite] = [0, 1].map(|side| self.world.bytes(&runs[side].ending.to_bytes()));
        self.world.contract.long_answer(&self.pact, &claim, &original, &rewrite);
        claim
    }

    /// Announces a contest that will show this proof.
    pub fn announce(&self, claim: u32, challenger: &Address, slice: u32, salt: &BytesN<32>, proof: &[u8]) {
        let env = &self.world.env;
        let mut preimage = self.world.bytes(b"faux-jumeaux/contest/1");
        preimage.append(&self.world.contract.address.clone().to_xdr(env));
        preimage.extend_from_array(&self.pact.to_be_bytes());
        preimage.extend_from_array(&claim.to_be_bytes());
        preimage.append(&challenger.clone().to_xdr(env));
        preimage.extend_from_array(&salt.to_array());
        preimage.extend_from_array(&slice.to_be_bytes());
        preimage.extend_from_array(&Sha.sha256(proof));
        let commitment: BytesN<32> = env.crypto().sha256(&preimage).into();
        self.world.contract.contest_commit(&self.pact, &claim, &commitment);
    }

    /// Contests a slice with this proof, all steps included.
    pub fn contest_with(&self, claim: u32, who: &Address, slice: u32, proof: &[u8]) -> Result<bool, Error> {
        // Another salt each time, so that the same thing can be announced twice.
        let salt = BytesN::from_array(&self.world.env, &[self.world.env.ledger().sequence() as u8; 32]);
        self.announce(claim, who, slice, &salt, proof);
        self.world.wait(self.terms().reveal_delay);
        let proof = self.world.bytes(proof);
        match self.world.contract.try_contest(&self.pact, &claim, who, &salt, &slice, &proof) {
            Ok(result) => Ok(result.unwrap()),
            Err(error) => Err(error.unwrap()),
        }
    }

    /// The same, with the proof an honest person would make.
    pub fn contest(&self, claim: u32, who: &Address, slice: usize, originals: usize) -> bool {
        let proof = match slice.checked_sub(originals) {
            None => prove(&self.files[0], &self.input, slice),
            Some(slice) => prove(&self.files[1], &self.input, slice),
        };
        self.contest_with(claim, who, slice as u32, &proof).unwrap()
    }

    pub fn stage(&self, claim: u32) -> LongStage {
        self.world.contract.long_claim(&self.pact, &claim).stage
    }

    pub fn balance(&self, who: &Address) -> i128 {
        self.world.token.balance(who)
    }

    /// Goes to the first ledger at which nobody can contest any more.
    pub fn wait_for_the_end(&self) {
        let terms = self.terms();
        self.world.wait(terms.contest_window + terms.reveal_delay + REVEAL_GRACE + 1);
    }
}
