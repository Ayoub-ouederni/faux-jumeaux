use faux_jumeaux_machine as machine;
use soroban_sdk::{contracttype, Address, Bytes, BytesN, Env, String};

/// What the client and the author of the rewrite agree on. Never changes once proposed.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Terms {
    /// Ordered the rewrite, and holds back part of its price.
    pub client: Address,
    /// Wrote the rewrite, and gets the money if nobody finds a difference in time.
    pub author: Address,
    pub token: Address,
    pub amount: i128,
    /// Part of `amount` that goes to whoever finds a difference, in basis points. The rest goes back
    /// to the client.
    pub hunter_share: u32,
    /// The program that is right by definition.
    pub original: BytesN<32>,
    pub rewrite: BytesN<32>,
    /// Steps the original may use. An input that needs more is left out.
    pub max_steps: u32,
    /// If not 0, a rewrite that writes to more than this many times the memory of the original, or runs
    /// out of memory where the original does not, is different. See `machine::uses_too_much_memory`.
    pub memory_factor: u32,
    /// Ledgers during which claims can be committed. Counted from the moment the author accepts, so
    /// that a slow author cannot shorten the hunt.
    pub claim_window: u32,
    /// Ledgers between committing a claim and revealing it.
    pub reveal_delay: u32,
    /// Ledgers a trial may last, or a hunter may take to send the list of a long claim. A winner never
    /// waits longer than this for an earlier trial, but may have to for an earlier long claim.
    pub trial_window: u32,
    /// What a hunter deposits with a long claim, in the token of the pact. Lost if the claim is false.
    pub bond: i128,
    /// Ledgers during which anybody may contest a long claim. 0 if this pact takes no long claims.
    pub contest_window: u32,
    /// What is being compared and where the sources are, in words.
    pub about: String,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// Funded by the client, not yet accepted by the author.
    Proposed,
    /// Claims are welcome.
    Open,
    /// A difference was proven, but the hunter must wait: an earlier trial may still succeed.
    Found(Winner),
    /// A difference was found, and paid for.
    Paid,
    /// No difference was found in time: the author was paid.
    Released,
    /// Withdrawn by the client before the author accepted.
    Cancelled,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Pact {
    pub terms: Terms,
    /// Last ledger at which a claim can be committed. 0 until the author accepts.
    pub claim_until: u32,
    pub status: Status,
    pub trials: Trials,
    /// What liars lost, on top of what their challengers got. It goes with the money of the pact: to the
    /// hunter who finds a difference or, if nobody does, to the author.
    pub forfeited: i128,
}

/// The trials and the long claims of a pact. Numbered from 1, in the order they were opened.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Trials {
    pub opened: u32,
    /// Trials without a ruling yet. Those that expired are counted until the next one is opened.
    pub running: u32,
    /// Last ledger at which any of them may still end.
    pub last_expiry: u32,
    /// Long claims that wait to be settled or proven false, however long ago that could have been done.
    pub answered: u32,
}

impl Trials {
    pub const NONE: Trials = Trials { opened: 0, running: 0, last_expiry: 0, answered: 0 };

    /// Last ledger at which one of these trials may still end, or 0 if none is running.
    pub fn running_until(&self, now: u32) -> u32 {
        if self.running == 0 || self.last_expiry < now {
            0
        } else {
            self.last_expiry
        }
    }

    /// Gives the next number to a trial that may last until `expires`. Also returns until when it will
    /// have to wait for the earlier ones, or 0.
    pub fn open(&mut self, now: u32, expires: u32) -> (u32, u32) {
        let waits_until = self.running_until(now);
        if waits_until == 0 {
            self.running = 0;
        }
        self.opened += 1;
        self.running += 1;
        self.last_expiry = self.last_expiry.max(expires);
        (self.opened, waits_until)
    }

    /// Counts one of them out, if it was still counted: it ended, and could last until `expires`.
    pub fn close(&mut self, now: u32, expires: u32) {
        if now <= expires {
            self.running -= 1;
        }
    }

    /// The same, for a long claim that had been answered.
    pub fn close_answered(&mut self, now: u32, expires: u32) {
        self.answered -= 1;
        self.close(now, expires);
    }
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Winner {
    pub hunter: Address,
    /// Number of the trial. A claim settled in one transaction comes after all trials opened so far.
    pub turn: u32,
    /// Last ledger at which an earlier trial may still take over.
    pub waits_until: u32,
}

/// See [`machine::Verdict`] for what each one means.
#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Same,
    DifferentOutput,
    RewriteCrashed,
    RewriteTooSlow,
    OriginalCrashed,
    OutOfScope,
    OriginalOutOfMemory,
    RewriteOutOfMemory,
    OriginalTooLong,
    RewriteTooHungry,
}

impl From<machine::Verdict> for Verdict {
    fn from(verdict: machine::Verdict) -> Self {
        match verdict {
            machine::Verdict::Same => Verdict::Same,
            machine::Verdict::DifferentOutput => Verdict::DifferentOutput,
            machine::Verdict::RewriteCrashed => Verdict::RewriteCrashed,
            machine::Verdict::RewriteTooSlow => Verdict::RewriteTooSlow,
            machine::Verdict::OriginalCrashed => Verdict::OriginalCrashed,
            machine::Verdict::OutOfScope => Verdict::OutOfScope,
            machine::Verdict::OriginalOutOfMemory => Verdict::OriginalOutOfMemory,
            machine::Verdict::RewriteOutOfMemory => Verdict::RewriteOutOfMemory,
            machine::Verdict::OriginalTooLong => Verdict::OriginalTooLong,
            machine::Verdict::RewriteTooHungry => Verdict::RewriteTooHungry,
        }
    }
}

/// What one program answered.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub steps: u32,
    /// Pages of 1 KB it wrote to.
    pub pages: u32,
    pub exit_code: u32,
    pub output_len: u32,
    /// SHA-256 of the output. In a long claim: its fingerprint, as `Ending::output` computes it.
    pub output: BytesN<32>,
}

impl Answer {
    /// The answer of a program that was not run.
    pub fn nothing(env: &Env) -> Self {
        let output = env.crypto().sha256(&Bytes::new(env)).into();
        Answer { steps: 0, pages: 0, exit_code: 0, output_len: 0, output }
    }
}

/// The outcome of a duel, as computed by the contract.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub verdict: Verdict,
    /// Did this earn the money?
    pub difference: bool,
    /// SHA-256 of the input.
    pub input: BytesN<32>,
    pub original: Answer,
    pub rewrite: Answer,
    /// Position of the first output byte that differs, if both programs finished.
    pub first_difference: Option<u32>,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// The original is running. It has done this many steps.
    Original(u32),
    /// The original has answered, and the rewrite is running. It has done this many steps.
    Rewrite(Answer, u32),
    Ruled(Report),
}

/// A duel spread over several transactions.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub hunter: Address,
    /// SHA-256 of the input.
    pub input: BytesN<32>,
    /// Last ledger at which it can advance.
    pub expires: u32,
    /// Last ledger at which a trial opened before this one may still succeed, or 0.
    pub waits_until: u32,
    pub stage: Stage,
}

/// A simulated computer between two steps of a trial. Its memory pages have their own entries.
#[contracttype]
#[derive(Clone)]
pub struct SavedRun {
    pub registers: Bytes,
    pub pc: u32,
    pub steps: u32,
    pub input_pos: u32,
    pub output_len: u32,
    /// One bit for each memory page that was put away.
    pub pages: Bytes,
    /// One bit for each memory page the program has written to. Those left blank are not put away.
    pub written: Bytes,
}

/// A claim about runs too long to be judged step by step: the hunter deposits a bond and lists the
/// fingerprints of both runs, which anybody may contest. See `long.rs`.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct LongClaim {
    pub hunter: Address,
    /// SHA-256 of the input.
    pub input: BytesN<32>,
    /// Number of slices of each run. The list has those of the original, then those of the rewrite.
    pub original_slices: u32,
    pub rewrite_slices: u32,
    /// Fingerprints each program starts from, worked out by the contract.
    pub original_start: BytesN<32>,
    pub rewrite_start: BytesN<32>,
    /// Fingerprints received so far.
    pub listed: u32,
    /// Last ledger to complete the list.
    pub list_until: u32,
    /// Last ledger at which a claim opened before this one may still succeed, or 0.
    pub waits_until: u32,
    /// Last ledger at which the claims that come after this one have to wait for it.
    pub expires: u32,
    pub stage: LongStage,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum LongStage {
    /// The hunter is sending the list.
    Listing,
    /// The list is complete and says this. The number is the last ledger to announce a contest.
    Answered(Report, u32),
    /// Nobody proved it wrong in time.
    Upheld(Report),
    /// The slice with this number was replayed and is false. The bond is lost.
    Refuted(u32),
    /// Given up before the list was complete.
    Withdrawn,
}

#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Original,
    Rewrite,
}

#[contracttype]
#[derive(Clone)]
pub enum Key {
    /// A program, under the SHA-256 of its file.
    Program(BytesN<32>),
    /// By number.
    Pact(u64),
    /// The ledger at which a commitment was made, by pact.
    Commitment(u64, BytesN<32>),
    /// By pact and trial number.
    Trial(u64, u32),
    TrialInput(u64, u32),
    TrialRun(u64, u32, Side),
    /// A memory page of the program that is running. The last number is the page.
    TrialPage(u64, u32, u32),
    /// A piece of the output of one program.
    TrialOutput(u64, u32, Side, u32),
    /// By pact and number. Numbers are shared with the trials.
    Long(u64, u32),
    LongInput(u64, u32),
    /// `RECORDS_PER_ENTRY` fingerprints. The last number counts the entries.
    LongList(u64, u32, u32),
    /// The ledger at which a contest was announced, by pact, long claim and commitment.
    Contest(u64, u32, BytesN<32>),
    /// Money of a token that could not be delivered to an account.
    Credit(Address, Address),
}
