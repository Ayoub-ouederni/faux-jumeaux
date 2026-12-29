use soroban_sdk::{contractevent, Address, BytesN};

use crate::types::Report;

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
