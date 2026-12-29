//! JSON parser (recursive descent, closely following the original cJSON algorithm).

use crate::{Error, Number, Value, NESTING_LIMIT};

const BOM: &[u8] = b"\xEF\xBB\xBF";

/// Parse a JSON string into a [`Value`].
///
/// Leading/trailing whitespace is ignored. A UTF-8 BOM at the start is also
/// accepted. Any trailing data after the first JSON value is ignored.
pub fn parse(input: &str) -> Result<Value, Error> {
    parse_with_opts(input, false)
}

/// Parse a JSON string with optional strict null-termination checking.
///
/// When `require_null_terminated` is `true`, an error is returned if any
/// non-whitespace data remains after the first JSON value.
pub fn parse_with_opts(input: &str, require_null_terminated: bool) -> Result<Value, Error> {
    let bytes = input.as_bytes();
    let mut buffer = ParseBuffer::new(bytes);

    buffer.skip_bom();
    buffer.skip_whitespace();

    let value = parse_value(&mut buffer, 0)?;

    if require_null_terminated {
        buffer.skip_whitespace();
        if !buffer.is_at_end() {
            return Err(Error::Parse {
                position: buffer.position,
                message: "trailing data after JSON value".to_string(),
            });
        }
    }

    Ok(value)
}

struct ParseBuffer<'a> {
    content: &'a [u8],
    position: usize,
}

impl<'a> ParseBuffer<'a> {
    fn new(content: &'a [u8]) -> Self {
        Self {
            content,
            position: 0,
        }
    }

    fn is_at_end(&self) -> bool {
        self.position >= self.content.len()
    }

    fn peek(&self, offset: usize) -> Option<u8> {
        self.content.get(self.position + offset).copied()
    }

    fn current(&self) -> Option<u8> {
        self.peek(0)
    }

    fn advance(&mut self, count: usize) {
        self.position = (self.position + count).min(self.content.len());
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.current() {
            if ch <= b' ' {
                self.advance(1);
            } else {
                break;
            }
        }
    }

    fn skip_bom(&mut self) {
        if self.position == 0 && self.content.starts_with(BOM) {
            self.advance(BOM.len());
        }
    }

    fn error(&self, message: impl Into<String>) -> Error {
        Error::Parse {
            position: self.position,
            message: message.into(),
        }
    }
}

fn parse_value(buffer: &mut ParseBuffer<'_>, depth: usize) -> Result<Value, Error> {
    if depth > NESTING_LIMIT {
        return Err(buffer.error("nesting depth exceeded"));
    }

    buffer.skip_whitespace();

    match buffer.current() {
        Some(b'n') => parse_null(buffer),
        Some(b'f') => parse_false(buffer),
        Some(b't') => parse_true(buffer),
        Some(b'"') => parse_string(buffer).map(Value::String),
        Some(b'-') | Some(b'0'..=b'9') => parse_number(buffer),
        Some(b'[') => parse_array(buffer, depth),
        Some(b'{') => parse_object(buffer, depth),
        _ => Err(buffer.error("expected JSON value")),
    }
}

fn parse_null(buffer: &mut ParseBuffer<'_>) -> Result<Value, Error> {
    if buffer.content.get(buffer.position..buffer.position + 4) == Some(b"null") {
        buffer.advance(4);
        Ok(Value::Null)
    } else {
        Err(buffer.error("expected 'null'"))
    }
}

fn parse_false(buffer: &mut ParseBuffer<'_>) -> Result<Value, Error> {
    if buffer.content.get(buffer.position..buffer.position + 5) == Some(b"false") {
        buffer.advance(5);
        Ok(Value::Bool(false))
    } else {
        Err(buffer.error("expected 'false'"))
    }
}

fn parse_true(buffer: &mut ParseBuffer<'_>) -> Result<Value, Error> {
    if buffer.content.get(buffer.position..buffer.position + 4) == Some(b"true") {
        buffer.advance(4);
        Ok(Value::Bool(true))
    } else {
        Err(buffer.error("expected 'true'"))
    }
}

fn parse_number(buffer: &mut ParseBuffer<'_>) -> Result<Value, Error> {
    let start = buffer.position;

    // Optional leading sign.
    if buffer.current() == Some(b'-') {
        buffer.advance(1);
    }

    // Integer part.
    if buffer.current() == Some(b'0') {
        buffer.advance(1);
    } else {
        match buffer.current() {
            Some(b'1'..=b'9') => {
                buffer.advance(1);
                while let Some(b'0'..=b'9') = buffer.current() {
                    buffer.advance(1);
                }
            }
            _ => {
                return Err(buffer.error("invalid number"));
            }
        }
    }

    // Fractional part.
    if buffer.current() == Some(b'.') {
        buffer.advance(1);
        if !matches!(buffer.current(), Some(b'0'..=b'9')) {
            return Err(buffer.error("invalid number: missing digits after decimal point"));
        }
        while let Some(b'0'..=b'9') = buffer.current() {
            buffer.advance(1);
        }
    }

    // Exponent part.
    if matches!(buffer.current(), Some(b'e') | Some(b'E')) {
        buffer.advance(1);
        if matches!(buffer.current(), Some(b'+') | Some(b'-')) {
            buffer.advance(1);
        }
        if !matches!(buffer.current(), Some(b'0'..=b'9')) {
            return Err(buffer.error("invalid number: missing exponent digits"));
        }
        while let Some(b'0'..=b'9') = buffer.current() {
            buffer.advance(1);
        }
    }

    let number_str = std::str::from_utf8(&buffer.content[start..buffer.position])
        .map_err(|_| buffer.error("number is not valid UTF-8"))?;
    let value: f64 = number_str
        .parse()
        .map_err(|_| buffer.error("invalid number format"))?;

    Ok(Value::Number(Number::new(value)))
}

fn parse_string(buffer: &mut ParseBuffer<'_>) -> Result<String, Error> {
    if buffer.current() != Some(b'"') {
        return Err(buffer.error("expected string"));
    }
    buffer.advance(1);

    let mut result = Vec::new();

    loop {
        let start = buffer.position;
        // Copy verbatim bytes until we hit a control character, backslash, or
        // closing quote. This preserves UTF-8 multi-byte sequences exactly as
        // cJSON does.
        while let Some(ch) = buffer.current() {
            if ch == b'"' || ch == b'\\' || ch < 0x20 {
                break;
            }
            buffer.advance(1);
        }
        result.extend_from_slice(&buffer.content[start..buffer.position]);

        match buffer.current() {
            None => return Err(buffer.error("unterminated string")),
            Some(b'"') => {
                buffer.advance(1);
                return String::from_utf8(result)
                    .map_err(|_| buffer.error("invalid UTF-8 in string"));
            }
            Some(b'\\') => {
                buffer.advance(1);
                match buffer.current() {
                    Some(b'"') => result.push(b'"'),
                    Some(b'\\') => result.push(b'\\'),
                    Some(b'/') => result.push(b'/'),
                    Some(b'b') => result.push(0x08),
                    Some(b'f') => result.push(0x0C),
                    Some(b'n') => result.push(b'\n'),
                    Some(b'r') => result.push(b'\r'),
                    Some(b't') => result.push(b'\t'),
                    Some(b'u') => {
                        buffer.advance(1);
                        let codepoint = parse_unicode_escape(buffer)?;
                        push_utf8_codepoint(&mut result, codepoint)?;
                        continue;
                    }
                    Some(ch) => {
                        return Err(buffer.error(format!(
                            "invalid escape sequence '\\{}'",
                            ch as char
                        )));
                    }
                    None => return Err(buffer.error("unterminated escape sequence")),
                }
                buffer.advance(1);
            }
            Some(_ch) => {
                // Only control characters (< 0x20) can reach here.
                return Err(buffer.error("unescaped control character in string"));
            }
        }
    }
}

fn push_utf8_codepoint(result: &mut Vec<u8>, codepoint: u32) -> Result<(), Error> {
    if codepoint > 0x10FFFF {
        return Err(Error::Parse {
            position: 0,
            message: "invalid unicode codepoint".to_string(),
        });
    }
    let mut buf = [0u8; 4];
    let ch = char::from_u32(codepoint).ok_or_else(|| Error::Parse {
        position: 0,
        message: "invalid unicode codepoint".to_string(),
    })?;
    let bytes = ch.encode_utf8(&mut buf).as_bytes();
    result.extend_from_slice(bytes);
    Ok(())
}

fn parse_unicode_escape(buffer: &mut ParseBuffer<'_>) -> Result<u32, Error> {
    let first = parse_hex4(buffer)?;

    // Surrogate pair?
    if (0xD800..=0xDBFF).contains(&first) {
        // Expect a second \uXXXX escape.
        if buffer.current() != Some(b'\\') || buffer.peek(1) != Some(b'u') {
            return Err(buffer.error("missing low surrogate in Unicode escape"));
        }
        buffer.advance(2);
        let second = parse_hex4(buffer)?;
        if !(0xDC00..=0xDFFF).contains(&second) {
            return Err(buffer.error("invalid low surrogate in Unicode escape"));
        }
        let codepoint = 0x10000 + (((first & 0x3FF) << 10) | (second & 0x3FF));
        Ok(codepoint)
    } else if (0xDC00..=0xDFFF).contains(&first) {
        Err(buffer.error("unexpected low surrogate in Unicode escape"))
    } else {
        Ok(first)
    }
}

fn parse_hex4(buffer: &mut ParseBuffer<'_>) -> Result<u32, Error> {
    let mut value = 0u32;
    for _ in 0..4 {
        match buffer.current() {
            Some(ch) => {
                let digit = match ch {
                    b'0'..=b'9' => ch - b'0',
                    b'A'..=b'F' => ch - b'A' + 10,
                    b'a'..=b'f' => ch - b'a' + 10,
                    _ => return Err(buffer.error("invalid hexadecimal digit")),
                };
                value = (value << 4) | u32::from(digit);
                buffer.advance(1);
            }
            None => return Err(buffer.error("incomplete Unicode escape")),
        }
    }
    Ok(value)
}

fn parse_array(buffer: &mut ParseBuffer<'_>, depth: usize) -> Result<Value, Error> {
    if buffer.current() != Some(b'[') {
        return Err(buffer.error("expected array"));
    }
    buffer.advance(1);
    buffer.skip_whitespace();

    let mut items = Vec::new();

    if buffer.current() == Some(b']') {
        buffer.advance(1);
        return Ok(Value::Array(items));
    }

    loop {
        let value = parse_value(buffer, depth + 1)?;
        items.push(value);
        buffer.skip_whitespace();

        match buffer.current() {
            Some(b',') => {
                buffer.advance(1);
                buffer.skip_whitespace();
                if buffer.current() == Some(b']') {
                    return Err(buffer.error("trailing comma in array"));
                }
            }
            Some(b']') => {
                buffer.advance(1);
                return Ok(Value::Array(items));
            }
            _ => return Err(buffer.error("expected ',' or ']' in array")),
        }
    }
}

fn parse_object(buffer: &mut ParseBuffer<'_>, depth: usize) -> Result<Value, Error> {
    if buffer.current() != Some(b'{') {
        return Err(buffer.error("expected object"));
    }
    buffer.advance(1);
    buffer.skip_whitespace();

    let mut items = Vec::new();

    if buffer.current() == Some(b'}') {
        buffer.advance(1);
        return Ok(Value::Object(items));
    }

    loop {
        buffer.skip_whitespace();
        let key = parse_string(buffer)?;
        buffer.skip_whitespace();

        if buffer.current() != Some(b':') {
            return Err(buffer.error("expected ':' after object key"));
        }
        buffer.advance(1);

        let value = parse_value(buffer, depth + 1)?;
        items.push((key, value));
        buffer.skip_whitespace();

        match buffer.current() {
            Some(b',') => {
                buffer.advance(1);
                buffer.skip_whitespace();
                if buffer.current() == Some(b'}') {
                    return Err(buffer.error("trailing comma in object"));
                }
            }
            Some(b'}') => {
                buffer.advance(1);
                return Ok(Value::Object(items));
            }
            _ => return Err(buffer.error("expected ',' or '}' in object")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_types() {
        assert!(parse("null").unwrap().is_null());
        assert!(parse("true").unwrap().is_true());
        assert!(parse("false").unwrap().is_false());
        assert_eq!(parse("42").unwrap().as_i32(), Some(42));
        assert_eq!(parse("-2.5").unwrap().as_f64(), Some(-2.5_f64));
        assert_eq!(parse(r#""hello""#).unwrap().as_str(), Some("hello"));
    }

    #[test]
    fn parse_complex() {
        let v = parse(r#"{"a":[1,2,{"b":null}],"c":"d"}"#).unwrap();
        assert!(v.is_object());
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn parse_unicode_and_surrogates() {
        assert_eq!(parse(r#""\u0041""#).unwrap().as_str(), Some("A"));
        assert_eq!(
            parse(r#""\uD83D\uDE00""#).unwrap().as_str(),
            Some("\u{1F600}")
        );
    }

    #[test]
    fn parse_bom_and_whitespace() {
        let v = parse("\u{FEFF}  null  ").unwrap();
        assert!(v.is_null());
    }

    #[test]
    fn reject_trailing_data_when_strict() {
        assert!(parse_with_opts("null  x", true).is_err());
        assert!(parse_with_opts("null  ", true).is_ok());
        assert!(parse_with_opts("null", true).is_ok());
    }

    #[test]
    fn parse_errors_have_positions() {
        let err = parse("{\"a\":}").unwrap_err();
        if let Error::Parse { position, .. } = err {
            assert_eq!(position, 5);
        } else {
            panic!("expected parse error");
        }
    }
}
