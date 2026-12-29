//! Who is right when an original and its rewrite are run on the same input.
//!
//! The original is the specification: whatever it answers is right. It runs first, and the rewrite is
//! only judged if the original gave an answer.

use crate::{Machine, Stop, Verdict};

/// A rewrite that needs more than this many times the steps of the original behaves differently.
/// Without this rule, a rewrite that never stops could never be challenged.
pub const SLOWDOWN: u32 = 4;
/// Steps a rewrite may always use, so that its start-up time does not count against it on tiny inputs. The
/// longest start measured is 33,025 steps, for one of the rewrites of cJSON in programs/third_party.
pub const MINIMUM_ALLOWANCE: u32 = 200_000;

/// Steps the rewrite may use, given what the original needed.
pub fn rewrite_allowance(original_steps: u32) -> u32 {
    original_steps.saturating_mul(SLOWDOWN).max(MINIMUM_ALLOWANCE)
}

/// Decides whether the original gave an answer the rewrite can be compared with.
pub fn rule_on_original(stop: Stop) -> Result<(), Verdict> {
    match stop {
        Stop::Exit => Ok(()),
        Stop::OutOfScope => Err(Verdict::OutOfScope),
        Stop::HeapFull | Stop::StackFull => Err(Verdict::OriginalOutOfMemory),
        Stop::Paused | Stop::OutputFull => Err(Verdict::OriginalTooLong),
        Stop::BadAccess | Stop::BadJump | Stop::BadInstruction => Err(Verdict::OriginalCrashed),
    }
}

/// Decides about the rewrite, once the original has answered. `Stop::Paused` must only be passed when
/// the rewrite has used up its [`rewrite_allowance`].
pub fn rule_on_rewrite(stop: Stop, same_answer: bool) -> Verdict {
    match stop {
        Stop::Exit if same_answer => Verdict::Same,
        // The original's output fitted, so one that does not fit is a different one.
        Stop::Exit | Stop::OutputFull => Verdict::DifferentOutput,
        Stop::Paused => Verdict::RewriteTooSlow,
        Stop::HeapFull | Stop::StackFull => Verdict::RewriteOutOfMemory,
        // Only the original can put an input out of scope; otherwise a rewrite could hide behind it.
        Stop::OutOfScope | Stop::BadAccess | Stop::BadJump | Stop::BadInstruction => {
            Verdict::RewriteCrashed
        }
    }
}

/// Position of the first byte that differs, or the length of the shorter one if it is a prefix of the
/// other.
pub fn first_difference(a: &[u8], b: &[u8]) -> Option<usize> {
    // Comparing whole blocks first keeps this cheap on the chain.
    const BLOCK: usize = 8;
    let blocks = a.chunks_exact(BLOCK).zip(b.chunks_exact(BLOCK));
    let same = blocks
        .take_while(|(x, y)| {
            u64::from_le_bytes((*x).try_into().unwrap_or_default())
                == u64::from_le_bytes((*y).try_into().unwrap_or_default())
        })
        .count()
        * BLOCK;
    let shorter = a.len().min(b.len());
    match (same..shorter).find(|&i| a[i] != b[i]) {
        Some(position) => Some(position),
        None if a.len() != b.len() => Some(shorter),
        None => None,
    }
}

/// How long a duel run in one go may last.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Steps the original may use, as agreed by the parties.
    pub original: u32,
    /// Steps both programs may use together here.
    pub total: u32,
}

/// The duel needs more than [`Limits::total`] steps: it says nothing about the programs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DoesNotFit;

/// Runs a whole duel in one go. Both machines must be fresh.
pub fn duel(
    original: &mut Machine,
    rewrite: &mut Machine,
    limits: Limits,
) -> Result<Verdict, DoesNotFit> {
    let stop = original.run(limits.original.min(limits.total));
    if stop == Stop::Paused && original.steps() <= limits.original {
        return Err(DoesNotFit);
    }
    if let Err(no_verdict) = rule_on_original(stop) {
        return Ok(no_verdict);
    }

    let allowance = rewrite_allowance(original.steps());
    let stop = rewrite.run(allowance.min(limits.total.saturating_sub(original.steps())));
    if stop == Stop::Paused && rewrite.steps() <= allowance {
        return Err(DoesNotFit);
    }
    let same = original.exit_code() == rewrite.exit_code()
        && first_difference(original.output(), rewrite.output()).is_none();
    Ok(rule_on_rewrite(stop, same))
}
