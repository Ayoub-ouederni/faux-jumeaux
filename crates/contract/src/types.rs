use faux_jumeaux_machine as machine;
use soroban_sdk::{contracttype, Address, BytesN, String};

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
    /// Last ledger at which a claim can be committed.
    pub claim_until: u32,
    /// Ledgers between committing a claim and revealing it.
    pub reveal_delay: u32,
    /// What is being compared and where the sources are, in words.
    pub about: String,
}

#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Funded by the client, not yet accepted by the author.
    Proposed,
    /// Claims are welcome.
    Open,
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
    pub status: Status,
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
        }
    }
}

/// What one program answered.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub steps: u32,
    pub exit_code: u32,
    pub output_len: u32,
    /// SHA-256 of the output.
    pub output: BytesN<32>,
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
#[derive(Clone)]
pub enum Key {
    /// A program, under the SHA-256 of its file.
    Program(BytesN<32>),
    /// Number of pacts so far.
    PactCount,
    Pact(u64),
    /// The ledger at which a commitment was made, by pact.
    Commitment(u64, BytesN<32>),
    /// Money of a token that could not be delivered to an account.
    Credit(Address, Address),
}
