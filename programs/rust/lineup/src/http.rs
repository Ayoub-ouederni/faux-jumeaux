//! See programs/adapters/http.h.
use picohttpparser_rs::{parse_headers, parse_request, parse_response, ChunkedDecoder, Header, ParseStatus};

const MAX_HEADERS: usize = 32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Part {
    start: i32,
    length: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Line {
    name: Part,
    value: Part,
}

#[repr(C)]
pub struct Message {
    result: i32,
    minor_version: i32,
    status: i32,
    method: Part,
    path: Part,
    reason: Part,
    header_count: i32,
    headers: [Line; MAX_HEADERS],
}

fn part(text: &[u8], found: Option<&[u8]>) -> Part {
    found.map_or(Part { start: -1, length: -1 }, |found| Part {
        start: (found.as_ptr() as usize - text.as_ptr() as usize) as i32,
        length: found.len() as i32,
    })
}

impl Message {
    fn keep(&mut self, text: &[u8], result: ParseStatus, headers: &[Header]) {
        self.result = result.code() as i32;
        self.header_count = headers.len() as i32;
        for (header, to) in headers.iter().zip(&mut self.headers) {
            *to = Line { name: part(text, header.name), value: part(text, Some(header.value)) };
        }
    }
}

/// # Safety
/// `text` must point to `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn read_request(text: *const u8, length: usize, message: &mut Message) {
    let text = core::slice::from_raw_parts(text, length);
    let request = parse_request(text, 0, MAX_HEADERS);
    message.keep(text, request.status, &request.headers);
    message.minor_version = request.minor_version;
    message.method = part(text, request.method);
    message.path = part(text, request.path);
}

/// # Safety
/// `text` must point to `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn read_response(text: *const u8, length: usize, message: &mut Message) {
    let text = core::slice::from_raw_parts(text, length);
    let response = parse_response(text, 0, MAX_HEADERS);
    message.keep(text, response.status, &response.headers);
    message.minor_version = response.minor_version;
    message.status = response.status_code;
    message.reason = part(text, response.message);
}

/// # Safety
/// `text` must point to `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn read_headers(text: *const u8, length: usize, message: &mut Message) {
    let text = core::slice::from_raw_parts(text, length);
    let found = parse_headers(text, 0, MAX_HEADERS);
    message.keep(text, found.status, &found.headers);
}

/// # Safety
/// `text` must point to `length` bytes.
#[no_mangle]
pub unsafe extern "C" fn decode_chunks(text: *mut u8, length: &mut usize) -> i32 {
    let text = core::slice::from_raw_parts_mut(text, *length);
    let mut buffer = text.to_vec();
    let outcome = ChunkedDecoder::new(true).decode(&mut buffer);
    // C decodes in place; what is behind the decoded part is not part of the answer.
    let decoded = &buffer[..outcome.decoded];
    text[..decoded.len()].copy_from_slice(decoded);
    *length = decoded.len();
    outcome.code as i32
}
