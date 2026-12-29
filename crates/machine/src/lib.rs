//! A small, deterministic RISC-V machine (RV32IM), and the rules for comparing two programs on it.
//!
//! The same source is compiled three times: into the Stellar contract, which rules on claims; into the
//! web page, which looks for differences; and natively, for the tests. The three can therefore never
//! disagree about what a program does or about who is right.
//!
//! # What a program sees
//!
//! | Address | Contents |
//! |---|---|
//! | `0 .. code_len` | code, readable, never writable |
//! | `code_len .. data_addr` | stack, growing down from `data_addr` |
//! | `data_addr ..` | initialised data, then zeroes up to [`RAM_SIZE`] |
//!
//! The stack sits right above the code on purpose: a stack that overflows hits memory that cannot be
//! written, so it is *noticed* ([`Stop::StackFull`]) instead of silently corrupting the heap and
//! faking a difference between two programs.
//!
//! There is no clock, no randomness, no file and no network. A program reads its input, writes its
//! output and exits, through the calls listed in [`call`].
#![no_std]

#[cfg(test)]
extern crate std;

mod decode;
mod duel;
mod execute;
mod image;
mod memory;
pub mod slice;

pub use duel::{
    first_difference, rewrite_allowance, rule_on_original, rule_on_rewrite, run_original, run_rewrite,
    uses_too_much_memory, DoesNotFit, Limits, Original, MINIMUM_ALLOWANCE, MINIMUM_MEMORY, SLOWDOWN,
};
pub use execute::{Machine, State};
pub use image::{BadImage, Image, HEADER_LEN, MAGIC};
pub use memory::Memory;

/// Memory of the simulated computer, in bytes.
pub const RAM_SIZE: usize = 16 << 20;
/// Longest code a program may have, in bytes.
pub const MAX_CODE: usize = 64 << 10;
/// Smallest stack a program may ask for, in bytes.
pub const MIN_STACK: usize = 1 << 10;
/// Longest output a program may write, in bytes.
pub const MAX_OUTPUT: usize = 128 << 10;
/// Most bytes one call can write. (One call can read the whole input.)
pub const MAX_TRANSFER: usize = 64 << 10;
/// Longest input, in bytes. It has to fit in one transaction with room to spare.
pub const MAX_INPUT: usize = 60_000;
/// Largest program file, in bytes: one Soroban storage entry, minus its key.
pub const MAX_PROGRAM: usize = 65_000;
/// Memory changes are tracked by pages of `1 << PAGE_SHIFT` bytes.
pub const PAGE_SHIFT: usize = 10;
pub const PAGE_SIZE: usize = 1 << PAGE_SHIFT;
pub const RAM_PAGES: usize = RAM_SIZE >> PAGE_SHIFT;

/// Calls a program makes with `ecall`: number in `a7`, arguments in `a0` and `a1`, result in `a0`.
pub mod call {
    /// `exit(code)`: the program is done.
    pub const EXIT: u32 = 0;
    /// `read(buffer, length) -> count`: takes the next bytes of the input, 0 at the end.
    pub const READ: u32 = 1;
    /// `write(buffer, length)`: appends to the output, at most [`MAX_TRANSFER`](crate::MAX_TRANSFER) bytes.
    pub const WRITE: u32 = 2;
    /// `out_of_memory()`: the heap is full. Never counts as a difference.
    pub const OUT_OF_MEMORY: u32 = 3;
    /// `out_of_scope()`: both parties agreed beforehand not to compare this input.
    pub const OUT_OF_SCOPE: u32 = 4;
    /// Same as [`EXIT`], under the number used by Linux and by the official `riscv-tests`.
    pub const EXIT_LINUX: u32 = 93;
}

/// Why the machine stopped.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Stop {
    /// The program called `exit`; its exit code is [`Machine::exit_code`].
    Exit = 0,
    /// The step allowance ran out. The machine can be resumed exactly where it is.
    Paused = 1,
    /// The program said its heap is full.
    HeapFull = 2,
    /// The stack grew into the code.
    StackFull = 3,
    /// The program said this input is outside what the parties agreed to compare.
    OutOfScope = 4,
    /// The program wrote more than [`MAX_OUTPUT`] bytes.
    OutputFull = 5,
    /// Read or write outside memory, or write over the code.
    BadAccess = 6,
    /// Jump outside the code, or to an address that is not a multiple of 4.
    BadJump = 7,
    /// Unknown instruction, unknown call, or `ebreak`.
    BadInstruction = 8,
}

impl Stop {
    pub fn from_number(number: u32) -> Option<Stop> {
        use Stop::*;
        [Exit, Paused, HeapFull, StackFull, OutOfScope, OutputFull, BadAccess, BadJump, BadInstruction]
            .into_iter()
            .find(|stop| *stop as u32 == number)
    }
}

/// The outcome of a comparison.
///
/// Only [`Verdict::is_difference`] ever costs the author of the rewrite anything. Running out of
/// memory is not a difference, unless the parties agreed on it beforehand (see
/// [`uses_too_much_memory`]): an input that merely announces a huge size would exhaust both programs in
/// different ways without either of them being wrong.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Verdict {
    /// Same output, same exit code.
    Same = 0,
    /// Both finished, with a different output or a different exit code.
    DifferentOutput = 1,
    /// The original finished; the rewrite crashed, or refused to answer.
    RewriteCrashed = 2,
    /// The original finished; the rewrite used more than [`SLOWDOWN`] times as many steps.
    RewriteTooSlow = 3,
    /// No verdict: the original itself crashes on this input, so it does not say what is right.
    OriginalCrashed = 4,
    /// No verdict: the parties agreed beforehand to leave this input out.
    OutOfScope = 5,
    /// No verdict: the original ran out of memory.
    OriginalOutOfMemory = 6,
    /// No verdict: the rewrite ran out of memory.
    RewriteOutOfMemory = 7,
    /// No verdict: the original did not finish within the agreed number of steps, or wrote more than
    /// [`MAX_OUTPUT`] bytes.
    OriginalTooLong = 8,
    /// Same answer, or out of memory, but the rewrite used too many times the memory of the original.
    /// Only if the parties agreed that this is a difference.
    RewriteTooHungry = 9,
}

impl Verdict {
    pub fn is_difference(self) -> bool {
        use Verdict::*;
        matches!(self, DifferentOutput | RewriteCrashed | RewriteTooSlow | RewriteTooHungry)
    }
}
