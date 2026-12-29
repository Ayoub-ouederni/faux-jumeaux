//! See programs/adapters/tokens.h.
use jsmn_rs::{Parser, Token};

#[repr(C)]
pub struct Found {
    kind: i32,
    start: i32,
    end: i32,
    size: i32,
}

/// # Safety
/// `text` must point to `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn count_tokens(text: *const u8, length: usize) -> i32 {
    let text = core::slice::from_raw_parts(text, length);
    Parser::new().count(text).map_or_else(|error| error.code(), |count| count as i32)
}

/// # Safety
/// `text` must point to `length` bytes, and `tokens` to `room` tokens.
#[no_mangle]
pub unsafe extern "C" fn read_tokens(text: *const u8, length: usize, tokens: *mut Found, room: usize) -> i32 {
    let text = core::slice::from_raw_parts(text, length);
    let mut found = vec![Token::default(); room];
    let count = match Parser::new().parse(text, &mut found) {
        Ok(count) => count,
        Err(error) => return error.code(),
    };
    // Where C has -1, the rewrite has None.
    let place = |at: Option<usize>| at.map_or(-1, |at| at as i32);
    for (token, to) in found[..count].iter().zip(core::slice::from_raw_parts_mut(tokens, room)) {
        *to = Found { kind: token.kind as i32, start: place(token.start), end: place(token.end), size: token.size as i32 };
    }
    count as i32
}
