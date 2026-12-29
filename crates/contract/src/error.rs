use soroban_sdk::contracterror;

/// Everything the contract can refuse, by name. The numbers are part of the interface.
#[contracterror]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Error {
    // Programs
    /// The file is not a `.fj` program, or its header lies.
    NotAProgram = 1,
    /// The program does not fit in one storage entry.
    ProgramTooLarge = 2,
    /// Nobody published a program with this hash.
    ProgramNotFound = 3,

    // Terms of a pact
    /// The amount held back must be positive.
    BadAmount = 10,
    /// The hunter's share must be between 1 and 10,000 basis points.
    BadShare = 11,
    /// Claims must be open for at least one ledger and at most a year.
    BadClaimWindow = 12,
    /// The reveal delay must be between 1 ledger and a day.
    BadRevealDelay = 13,
    /// The step limit is zero or too large.
    BadStepLimit = 14,
    /// The trial window is too short for the step limit, or longer than a week.
    BadTrialWindow = 15,
    /// Original and rewrite are the same program.
    SameProgram = 16,
    /// The token delivered less than the amount asked.
    TokenTookAFee = 17,
    /// Another pact has this number: choose a different one.
    NumberTaken = 18,

    // Life of a pact
    PactNotFound = 20,
    /// The author of the rewrite has not accepted the pact yet.
    PactNotAccepted = 21,
    /// The pact was accepted: it can no longer be cancelled or accepted again.
    PactAlreadyAccepted = 22,
    /// A difference was already paid for. The money is gone.
    AlreadyPaid = 23,
    /// Nobody found a difference in time and the author was paid.
    AlreadyReleased = 24,
    /// The client withdrew the pact before it was accepted.
    PactCancelled = 25,
    /// The author cannot be paid while a claim may still arrive.
    TooEarlyToRelease = 26,

    // Claims
    /// The deadline for new claims has passed.
    ClaimsClosed = 30,
    /// This exact commitment is already recorded.
    AlreadyCommitted = 31,
    /// Nothing was committed for this pact, hunter, salt and input. A claim copied from someone else,
    /// made for another pact, or already used ends here.
    NoSuchCommitment = 32,
    /// The commitment is too recent: wait for the reveal delay.
    RevealTooEarly = 33,
    /// The time to reveal has passed.
    RevealTooLate = 34,
    InputTooLong = 35,
    /// The duel does not fit in one transaction: open a trial, which spreads it over several.
    NeedsTrial = 36,

    // Trials
    TrialNotFound = 40,
    /// This trial already has its ruling.
    TrialOver = 41,
    /// This trial did not end in time. Commit the claim again to open a new one.
    TrialExpired = 42,
    /// A difference was already proven by a claim that comes first.
    DifferenceFound = 43,
    /// No difference is waiting to be paid for.
    NothingToSettle = 44,
    /// An earlier trial may still succeed.
    TooEarlyToSettle = 45,

    /// Nothing is waiting for this account.
    NothingToWithdraw = 50,
}
