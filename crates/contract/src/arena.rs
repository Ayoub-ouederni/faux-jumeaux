//! Memory for the simulated computer. There is room for a single one: the two programs take turns.

use faux_jumeaux_machine::{slice::MAX_SIBLINGS, Memory, MAX_OUTPUT};

use crate::MAX_INPUT;

pub struct Arena {
    pub memory: Memory,
    /// What the original wrote, while the rewrite runs.
    pub expected: [u8; MAX_OUTPUT],
    pub input: [u8; MAX_INPUT],
    /// Fingerprints shown to contest a long claim.
    pub siblings: [u8; 32 * MAX_SIBLINGS],
}

/// Lends a blank arena.
///
/// On the chain it is a `static`: zeroed memory costs nothing there, while clearing it by hand would
/// cost more than most duels. Each call of the contract runs in a new WebAssembly instance, so the
/// static is blank at the start of every call; it can be lent only once per call.
#[cfg(target_family = "wasm")]
pub fn with_arena<T>(work: impl FnOnce(&mut Arena) -> T) -> T {
    static mut ARENA: Arena = Arena {
        memory: Memory::EMPTY,
        expected: [0; MAX_OUTPUT],
        input: [0; MAX_INPUT],
        siblings: [0; 32 * MAX_SIBLINGS],
    };
    static mut LENT: bool = false;
    // SAFETY: contracts have a single thread, and `LENT` makes sure that no second reference is ever
    // created, even through a nested call.
    unsafe {
        assert!(!LENT);
        LENT = true;
        work(&mut *(&raw mut ARENA))
    }
}

/// Lends a blank arena (native build, used by the tests only).
#[cfg(not(target_family = "wasm"))]
pub fn with_arena<T>(work: impl FnOnce(&mut Arena) -> T) -> T {
    extern crate std;
    // SAFETY: an arena is made of integers only, for which all zeroes is a valid value.
    let mut arena = unsafe { std::boxed::Box::<Arena>::new_zeroed().assume_init() };
    work(&mut arena)
}
