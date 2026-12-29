//! See programs/adapters/json.h.

extern "C" {
    fn refuse();
    fn write_back(text: *const u8, length: usize);
}

/// # Safety
/// `text` must point to `length` bytes of UTF-8. json.c checks it.
#[no_mangle]
pub unsafe extern "C" fn read_and_write_back(text: *const u8, length: usize) {
    let bytes = core::slice::from_raw_parts(text, length);
    match echo(core::str::from_utf8_unchecked(bytes)) {
        Some(written) => write_back(written.as_ptr(), written.len()),
        None => refuse(),
    }
}

#[cfg(feature = "json-manual")]
fn echo(text: &str) -> Option<String> {
    json_manual::parse(text).ok().map(|value| json_manual::print_unformatted(&value))
}

#[cfg(feature = "json-claude")]
fn echo(text: &str) -> Option<String> {
    json_claude::JsonValue::parse(text).ok().map(|value| value.print_unformatted())
}

#[cfg(feature = "json-codex")]
fn echo(text: &str) -> Option<String> {
    json_codex::CJson::parse(text).ok()?.print_unformatted().ok()
}

#[cfg(feature = "json-gemini")]
fn echo(text: &str) -> Option<String> {
    json_gemini::parse(text).ok().map(|value| json_gemini::print_unformatted(&value))
}

#[cfg(feature = "json-qwen")]
fn echo(text: &str) -> Option<String> {
    json_qwen::parse(text).ok().map(|value| json_qwen::print_unformatted(&value))
}

#[cfg(feature = "json-kimi1")]
fn echo(text: &str) -> Option<String> {
    json_kimi1::parse(text).ok().map(|value| json_kimi1::print_unformatted(&value))
}

#[cfg(feature = "json-kimi2")]
fn echo(text: &str) -> Option<String> {
    json_kimi2::parse(text).ok().map(|value| json_kimi2::print_unformatted(&value))
}

#[cfg(feature = "json-kimi3")]
fn echo(text: &str) -> Option<String> {
    json_kimi3::parse(text).ok().map(|value| json_kimi3::print_unformatted(&value))
}

#[cfg(feature = "json-kimi4")]
fn echo(text: &str) -> Option<String> {
    json_kimi4::parser::parse(text).ok().map(|value| json_kimi4::printer::print_unformatted(&value))
}

#[cfg(feature = "json-kimi5")]
fn echo(text: &str) -> Option<String> {
    json_kimi5::parse(text).ok().map(|value| value.print_unformatted())
}
