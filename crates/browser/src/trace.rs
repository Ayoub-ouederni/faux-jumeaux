//! Long runs, slice by slice: the fingerprints a long claim lists, and the proof that contests one.
//!
//! Usage: load a program as for a duel and write an input; call `trace_begin`, then `trace_slice` until it
//! returns something else than 1 (paused). After each call, the fingerprint is at `trace_buffer()`.

use faux_jumeaux_machine::slice::{longest_rewrite, Before, Hash, Sha256, Tracer, ENDING_LEN, MAX_PROOF};
use faux_jumeaux_machine::{Image, HEADER_LEN};
use sha2::Digest;

use crate::bench;

struct Software;

impl Sha256 for Software {
    fn sha256(&self, bytes: &[u8]) -> Hash {
        sha2::Sha256::digest(bytes).into()
    }
}

struct Desk {
    tracer: Tracer,
    before: Before,
    image: Option<Image>,
    /// Where results are left: a fingerprint, an ending or a proof.
    result: [u8; MAX_PROOF],
}

static mut DESK: Desk =
    Desk { tracer: Tracer::EMPTY, before: Before::EMPTY, image: None, result: [0; MAX_PROOF] };

/// # Safety
/// As for [`bench`].
unsafe fn desk() -> &'static mut Desk {
    &mut *(&raw mut DESK)
}

#[no_mangle]
pub extern "C" fn trace_buffer() -> *const u8 {
    unsafe { desk() }.result.as_ptr()
}

/// Starts a run of the program of `side`. Leaves the fingerprint it starts from.
#[no_mangle]
pub extern "C" fn trace_begin(side: usize) {
    let (desk, side) = unsafe { (desk(), &bench().sides[side]) };
    let image = side.image.expect("no program loaded");
    desk.image = Some(image);
    let hash = desk.tracer.begin(&Software, &image, &side.file[HEADER_LEN..side.file_len]);
    desk.result[..32].copy_from_slice(&hash);
}

/// Runs the next slice. Leaves its fingerprint, and returns the number of the
/// [`faux_jumeaux_machine::Stop`].
#[no_mangle]
pub extern "C" fn trace_slice(input_len: usize) -> u32 {
    let desk = unsafe { desk() };
    let input = unsafe { &bench().input[..input_len] };
    let image = desk.image.expect("no run started");
    let hash = desk.tracer.slice(&Software, &image, input);
    desk.result[..32].copy_from_slice(&hash);
    desk.tracer.ending().checkpoint.stop as u32
}

/// Steps done so far.
#[no_mangle]
pub extern "C" fn trace_steps() -> u32 {
    unsafe { desk() }.tracer.ending().checkpoint.state.steps
}

/// Steps after which the rewrite is too slow, given what the original needed.
#[no_mangle]
pub extern "C" fn trace_limit(original_steps: u32) -> u32 {
    longest_rewrite(original_steps)
}

/// Leaves the ending of the run, and returns its length.
#[no_mangle]
pub extern "C" fn trace_ending() -> usize {
    let desk = unsafe { desk() };
    desk.result[..ENDING_LEN].copy_from_slice(&desk.tracer.ending().to_bytes());
    ENDING_LEN
}

/// Output of the run so far; its length comes with the ending.
#[no_mangle]
pub extern "C" fn trace_output() -> *const u8 {
    unsafe { desk() }.tracer.memory.output(0).as_ptr()
}

/// Runs the next slice and leaves what the contract needs to replay it. Returns the length.
#[no_mangle]
pub extern "C" fn trace_prove(input_len: usize) -> usize {
    let desk = unsafe { desk() };
    let input = unsafe { &bench().input[..input_len] };
    let image = desk.image.expect("no run started");
    desk.tracer.prove(&Software, &image, input, &mut desk.before, &mut desk.result)
}
