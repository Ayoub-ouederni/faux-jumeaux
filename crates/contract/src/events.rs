use soroban_sdk::{contractevent, Address, BytesN};

use crate::types::{Report, Side};

#[contractevent]
pub struct ProgramPublished {
    #[topic]
    pub program: BytesN<32>,
    pub size: u32,
}

#[contractevent]
pub struct PactProposed {
    #[topic]
    pub pact: u64,
    #[topic]
    pub client: Address,
    #[topic]
    pub author: Address,
    pub token: Address,
    pub amount: i128,
}

#[contractevent]
pub struct PactAccepted {
    #[topic]
    pub pact: u64,
    pub claim_until: u32,
}

#[contractevent]
pub struct PactCancelled {
    #[topic]
    pub pact: u64,
}

/// The deadline passed without a difference.
#[contractevent]
pub struct PactReleased {
    #[topic]
    pub pact: u64,
}

#[contractevent]
pub struct ClaimCommitted {
    #[topic]
    pub pact: u64,
    pub commitment: BytesN<32>,
}

/// The contract ran both programs and ruled. Refused claims are recorded here too.
#[contractevent]
pub struct ClaimRuled {
    #[topic]
    pub pact: u64,
    #[topic]
    pub hunter: Address,
    pub report: Report,
}

#[contractevent]
pub struct TrialOpened {
    #[topic]
    pub pact: u64,
    #[topic]
    pub trial: u32,
    #[topic]
    pub hunter: Address,
    pub input: BytesN<32>,
    pub expires: u32,
}

#[contractevent]
pub struct TrialAdvanced {
    #[topic]
    pub pact: u64,
    #[topic]
    pub trial: u32,
    /// The program that ran, and the steps it has done so far.
    pub side: Side,
    pub steps: u32,
}

/// A difference was proven, but a trial opened earlier may still take over until `waits_until`.
#[contractevent]
pub struct WinnerWaits {
    #[topic]
    pub pact: u64,
    #[topic]
    pub hunter: Address,
    pub waits_until: u32,
}

#[contractevent]
pub struct LongOpened {
    #[topic]
    pub pact: u64,
    #[topic]
    pub claim: u32,
    #[topic]
    pub hunter: Address,
    pub input: BytesN<32>,
    pub slices: u32,
}

/// The list of a long claim is complete, and can be contested until the ledger `contest_until`.
#[contractevent]
pub struct LongAnswered {
    #[topic]
    pub pact: u64,
    #[topic]
    pub claim: u32,
    pub report: Report,
    pub contest_until: u32,
}

/// The contract replayed one slice of a long claim. If it was false, the claim is over.
#[contractevent]
pub struct SliceReplayed {
    #[topic]
    pub pact: u64,
    #[topic]
    pub claim: u32,
    #[topic]
    pub challenger: Address,
    pub slice: u32,
    pub was_false: bool,
}

#[contractevent]
pub struct Paid {
    #[topic]
    pub pact: u64,
    #[topic]
    pub to: Address,
    pub token: Address,
    pub amount: i128,
    /// False if the token refused the transfer: the amount then waits for `withdraw`.
    pub delivered: bool,
}
