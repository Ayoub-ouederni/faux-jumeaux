//! The rewrites of the line-up, called the way programs/adapters/{json,tokens,http}.h ask for.
//! Only the calls are here: what is compared is in the C files, which the originals share.

#[cfg(feature = "http-port")]
mod http;
#[cfg(any(
    feature = "json-manual",
    feature = "json-claude",
    feature = "json-codex",
    feature = "json-gemini",
    feature = "json-qwen",
    feature = "json-kimi1",
    feature = "json-kimi2",
    feature = "json-kimi3",
    feature = "json-kimi4",
    feature = "json-kimi5"
))]
mod json;
#[cfg(feature = "tokens-port")]
mod tokens;
