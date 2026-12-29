use crate::{Error, JsonValue};

const NESTING_LIMIT: usize = 1000;

struct ParseBuffer<'a> {
    content: &'a [u8],
    offset: usize,
    depth: usize,
}

impl<'a> ParseBuffer<'a> {
    fn new(content: &'a [u8]) -> Self {
        ParseBuffer {
            content,
            offset: 0,
            depth: 0,
        }
    }

    fn can_read(&self, size: usize) -> bool {
        self.offset + size <= self.content.len()
    }

    fn can_access(&self, index: usize) -> bool {
        self.offset + index < self.content.len()
    }

    fn current_byte(&self) -> Option<u8> {
        self.content.get(self.offset).copied()
    }

    fn remaining(&self) -> &[u8] {
        &self.content[self.offset..]
    }

    fn skip_whitespace(&mut self) {
        while self.offset < self.content.len() && self.content[self.offset] <= b' ' {
            self.offset += 1;
        }
    }

    fn skip_utf8_bom(&mut self) {
        if self.offset == 0
            && self.content.len() >= 3
            && self.content[0] == 0xEF
            && self.content[1] == 0xBB
            && self.content[2] == 0xBF
        {
            self.offset += 3;
        }
    }
}

pub fn parse(input: &str) -> Result<JsonValue, Error> {
    parse_with_opts(input, false)
}

pub fn parse_with_opts(input: &str, require_null_terminated: bool) -> Result<JsonValue, Error> {
    if input.is_empty() {
        return Err(Error::ParseError {
            position: 0,
            message: "empty input".to_string(),
        });
    }

    let mut buffer = ParseBuffer::new(input.as_bytes());
    buffer.skip_utf8_bom();
    buffer.skip_whitespace();

    let value = parse_value(&mut buffer)?;

    if require_null_terminated {
        buffer.skip_whitespace();
        if buffer.offset < buffer.content.len() && buffer.content[buffer.offset] != b'\0' {
            return Err(Error::ParseError {
                position: buffer.offset,
                message: "trailing content after JSON value".to_string(),
            });
        }
    }

    Ok(value)
}

fn parse_value(buffer: &mut ParseBuffer) -> Result<JsonValue, Error> {
    let byte = buffer.current_byte().ok_or_else(|| Error::ParseError {
        position: buffer.offset,
        message: "unexpected end of input".to_string(),
    })?;

    match byte {
        b'n' => parse_null(buffer),
        b't' => parse_true(buffer),
        b'f' => parse_false(buffer),
        b'"' => parse_string(buffer),
        b'-' | b'0'..=b'9' => parse_number(buffer),
        b'[' => parse_array(buffer),
        b'{' => parse_object(buffer),
        _ => Err(Error::ParseError {
            position: buffer.offset,
            message: format!("unexpected character '{}'", byte as char),
        }),
    }
}

fn parse_null(buffer: &mut ParseBuffer) -> Result<JsonValue, Error> {
    if buffer.can_read(4) && &buffer.remaining()[..4] == b"null" {
        buffer.offset += 4;
        Ok(JsonValue::Null)
    } else {
        Err(Error::ParseError {
            position: buffer.offset,
            message: "expected 'null'".to_string(),
        })
    }
}

fn parse_true(buffer: &mut ParseBuffer) -> Result<JsonValue, Error> {
    if buffer.can_read(4) && &buffer.remaining()[..4] == b"true" {
        buffer.offset += 4;
        Ok(JsonValue::Bool(true))
    } else {
        Err(Error::ParseError {
            position: buffer.offset,
            message: "expected 'true'".to_string(),
        })
    }
}

fn parse_false(buffer: &mut ParseBuffer) -> Result<JsonValue, Error> {
    if buffer.can_read(5) && &buffer.remaining()[..5] == b"false" {
        buffer.offset += 5;
        Ok(JsonValue::Bool(false))
    } else {
        Err(Error::ParseError {
            position: buffer.offset,
            message: "expected 'false'".to_string(),
        })
    }
}

fn parse_number(buffer: &mut ParseBuffer) -> Result<JsonValue, Error> {
    let start = buffer.offset;

    // Collect number characters
    while buffer.can_access(0) {
        match buffer.content[buffer.offset] {
            b'0'..=b'9' | b'+' | b'-' | b'e' | b'E' | b'.' => {
                buffer.offset += 1;
            }
            _ => break,
        }
    }

    if buffer.offset == start {
        return Err(Error::ParseError {
            position: start,
            message: "expected number".to_string(),
        });
    }

    let number_str = std::str::from_utf8(&buffer.content[start..buffer.offset]).map_err(|_| {
        Error::ParseError {
            position: start,
            message: "invalid UTF-8 in number".to_string(),
        }
    })?;

    let number: f64 = number_str.parse().map_err(|_| Error::ParseError {
        position: start,
        message: format!("invalid number: {}", number_str),
    })?;

    if !number.is_finite() {
        return Err(Error::ParseError {
            position: start,
            message: format!("number out of range: {}", number_str),
        });
    }

    Ok(JsonValue::Number(number))
}

fn parse_hex4(input: &[u8]) -> Option<u32> {
    if input.len() < 4 {
        return None;
    }

    let mut h: u32 = 0;
    for &byte in &input[..4] {
        h <<= 4;
        match byte {
            b'0'..=b'9' => h |= (byte - b'0') as u32,
            b'A'..=b'F' => h |= (byte - b'A' + 10) as u32,
            b'a'..=b'f' => h |= (byte - b'a' + 10) as u32,
            _ => return None,
        }
    }

    Some(h)
}

fn parse_string(buffer: &mut ParseBuffer) -> Result<JsonValue, Error> {
    let s = parse_string_content(buffer)?;
    Ok(JsonValue::String(s))
}

fn parse_string_content(buffer: &mut ParseBuffer) -> Result<String, Error> {
    if buffer.current_byte() != Some(b'"') {
        return Err(Error::ParseError {
            position: buffer.offset,
            message: "expected '\"'".to_string(),
        });
    }

    buffer.offset += 1; // skip opening quote
    let mut output: Vec<u8> = Vec::new();

    loop {
        if buffer.offset >= buffer.content.len() {
            return Err(Error::ParseError {
                position: buffer.offset,
                message: "unterminated string".to_string(),
            });
        }

        let byte = buffer.content[buffer.offset];

        if byte == b'"' {
            buffer.offset += 1; // skip closing quote
            return String::from_utf8(output).map_err(|_| Error::ParseError {
                position: buffer.offset,
                message: "invalid UTF-8".to_string(),
            });
        }

        if byte == b'\\' {
            buffer.offset += 1;

            if buffer.offset >= buffer.content.len() {
                return Err(Error::ParseError {
                    position: buffer.offset,
                    message: "unterminated escape sequence".to_string(),
                });
            }

            match buffer.content[buffer.offset] {
                b'b' => {
                    output.push(0x08);
                    buffer.offset += 1;
                }
                b'f' => {
                    output.push(0x0C);
                    buffer.offset += 1;
                }
                b'n' => {
                    output.push(b'\n');
                    buffer.offset += 1;
                }
                b'r' => {
                    output.push(b'\r');
                    buffer.offset += 1;
                }
                b't' => {
                    output.push(b'\t');
                    buffer.offset += 1;
                }
                b'"' => {
                    output.push(b'"');
                    buffer.offset += 1;
                }
                b'\\' => {
                    output.push(b'\\');
                    buffer.offset += 1;
                }
                b'/' => {
                    output.push(b'/');
                    buffer.offset += 1;
                }
                b'u' => {
                    buffer.offset += 1; // skip 'u'

                    if buffer.offset + 4 > buffer.content.len() {
                        return Err(Error::ParseError {
                            position: buffer.offset,
                            message: "incomplete unicode escape".to_string(),
                        });
                    }

                    let first_code =
                        parse_hex4(&buffer.content[buffer.offset..]).ok_or_else(|| {
                            Error::ParseError {
                                position: buffer.offset,
                                message: "invalid hex in unicode escape".to_string(),
                            }
                        })?;
                    buffer.offset += 4;

                    let codepoint = if (0xD800..=0xDBFF).contains(&first_code) {
                        // High surrogate — expect low surrogate
                        if buffer.offset + 6 > buffer.content.len()
                            || buffer.content[buffer.offset] != b'\\'
                            || buffer.content[buffer.offset + 1] != b'u'
                        {
                            return Err(Error::ParseError {
                                position: buffer.offset,
                                message: "missing low surrogate in surrogate pair".to_string(),
                            });
                        }
                        buffer.offset += 2; // skip \u

                        let second_code = parse_hex4(&buffer.content[buffer.offset..])
                            .ok_or_else(|| Error::ParseError {
                                position: buffer.offset,
                                message: "invalid hex in low surrogate".to_string(),
                            })?;
                        buffer.offset += 4;

                        if !(0xDC00..=0xDFFF).contains(&second_code) {
                            return Err(Error::ParseError {
                                position: buffer.offset,
                                message: "invalid low surrogate".to_string(),
                            });
                        }

                        0x10000 + (((first_code & 0x3FF) << 10) | (second_code & 0x3FF))
                    } else if (0xDC00..=0xDFFF).contains(&first_code) {
                        return Err(Error::ParseError {
                            position: buffer.offset,
                            message: "unexpected low surrogate".to_string(),
                        });
                    } else {
                        first_code
                    };

                    let ch = char::from_u32(codepoint).ok_or_else(|| Error::ParseError {
                        position: buffer.offset,
                        message: format!("invalid unicode codepoint: U+{:04X}", codepoint),
                    })?;
                    let mut buf = [0u8; 4];
                    let encoded = ch.encode_utf8(&mut buf);
                    output.extend_from_slice(encoded.as_bytes());
                }
                other => {
                    return Err(Error::ParseError {
                        position: buffer.offset,
                        message: format!("invalid escape character: '{}'", other as char),
                    });
                }
            }
        } else {
            // Regular byte — copy as-is, validate UTF-8 at the end
            output.push(byte);
            buffer.offset += 1;
        }
    }
}

fn parse_array(buffer: &mut ParseBuffer) -> Result<JsonValue, Error> {
    if buffer.depth >= NESTING_LIMIT {
        return Err(Error::ParseError {
            position: buffer.offset,
            message: "nesting too deep".to_string(),
        });
    }
    buffer.depth += 1;

    buffer.offset += 1; // skip '['
    buffer.skip_whitespace();

    let mut items = Vec::new();

    if buffer.current_byte() == Some(b']') {
        buffer.offset += 1;
        buffer.depth -= 1;
        return Ok(JsonValue::Array(items));
    }

    loop {
        buffer.skip_whitespace();
        let value = parse_value(buffer)?;
        items.push(value);
        buffer.skip_whitespace();

        match buffer.current_byte() {
            Some(b',') => {
                buffer.offset += 1;
            }
            Some(b']') => {
                buffer.offset += 1;
                buffer.depth -= 1;
                return Ok(JsonValue::Array(items));
            }
            _ => {
                return Err(Error::ParseError {
                    position: buffer.offset,
                    message: "expected ',' or ']' in array".to_string(),
                });
            }
        }
    }
}

fn parse_object(buffer: &mut ParseBuffer) -> Result<JsonValue, Error> {
    if buffer.depth >= NESTING_LIMIT {
        return Err(Error::ParseError {
            position: buffer.offset,
            message: "nesting too deep".to_string(),
        });
    }
    buffer.depth += 1;

    buffer.offset += 1; // skip '{'
    buffer.skip_whitespace();

    let mut items = Vec::new();

    if buffer.current_byte() == Some(b'}') {
        buffer.offset += 1;
        buffer.depth -= 1;
        return Ok(JsonValue::Object(items));
    }

    loop {
        buffer.skip_whitespace();

        // Parse key
        if buffer.current_byte() != Some(b'"') {
            return Err(Error::ParseError {
                position: buffer.offset,
                message: "expected string key in object".to_string(),
            });
        }
        let key = parse_string_content(buffer)?;

        buffer.skip_whitespace();

        // Expect ':'
        if buffer.current_byte() != Some(b':') {
            return Err(Error::ParseError {
                position: buffer.offset,
                message: "expected ':' after object key".to_string(),
            });
        }
        buffer.offset += 1;

        buffer.skip_whitespace();

        // Parse value
        let value = parse_value(buffer)?;
        items.push((key, value));

        buffer.skip_whitespace();

        match buffer.current_byte() {
            Some(b',') => {
                buffer.offset += 1;
            }
            Some(b'}') => {
                buffer.offset += 1;
                buffer.depth -= 1;
                return Ok(JsonValue::Object(items));
            }
            _ => {
                return Err(Error::ParseError {
                    position: buffer.offset,
                    message: "expected ',' or '}' in object".to_string(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_null_value() {
        assert!(matches!(parse("null").unwrap(), JsonValue::Null));
    }

    #[test]
    fn parse_true_value() {
        assert!(matches!(parse("true").unwrap(), JsonValue::Bool(true)));
    }

    #[test]
    fn parse_false_value() {
        assert!(matches!(parse("false").unwrap(), JsonValue::Bool(false)));
    }

    #[test]
    fn parse_integer() {
        match parse("42").unwrap() {
            JsonValue::Number(n) => assert_eq!(n, 42.0),
            _ => panic!("expected number"),
        }
    }

    #[test]
    fn parse_negative_number() {
        match parse("-3.14").unwrap() {
            JsonValue::Number(n) => assert!((n - (-3.14)).abs() < f64::EPSILON),
            _ => panic!("expected number"),
        }
    }

    #[test]
    fn parse_scientific_notation() {
        match parse("1.5e10").unwrap() {
            JsonValue::Number(n) => assert_eq!(n, 1.5e10),
            _ => panic!("expected number"),
        }
    }

    #[test]
    fn parse_simple_string() {
        match parse("\"hello\"").unwrap() {
            JsonValue::String(s) => assert_eq!(s, "hello"),
            _ => panic!("expected string"),
        }
    }

    #[test]
    fn parse_string_with_escapes() {
        match parse(r#""hello\nworld""#).unwrap() {
            JsonValue::String(s) => assert_eq!(s, "hello\nworld"),
            _ => panic!("expected string"),
        }
    }

    #[test]
    fn parse_string_with_unicode() {
        match parse(r#""\u0048\u0065\u006C\u006C\u006F""#).unwrap() {
            JsonValue::String(s) => assert_eq!(s, "Hello"),
            _ => panic!("expected string"),
        }
    }

    #[test]
    fn parse_surrogate_pair() {
        // U+1F600 (grinning face) = \uD83D\uDE00
        match parse(r#""\uD83D\uDE00""#).unwrap() {
            JsonValue::String(s) => assert_eq!(s, "\u{1F600}"),
            _ => panic!("expected string"),
        }
    }

    #[test]
    fn parse_empty_array() {
        match parse("[]").unwrap() {
            JsonValue::Array(a) => assert!(a.is_empty()),
            _ => panic!("expected array"),
        }
    }

    #[test]
    fn parse_simple_array() {
        match parse("[1, 2, 3]").unwrap() {
            JsonValue::Array(a) => assert_eq!(a.len(), 3),
            _ => panic!("expected array"),
        }
    }

    #[test]
    fn parse_empty_object() {
        match parse("{}").unwrap() {
            JsonValue::Object(o) => assert!(o.is_empty()),
            _ => panic!("expected object"),
        }
    }

    #[test]
    fn parse_simple_object() {
        match parse(r#"{"key": "value"}"#).unwrap() {
            JsonValue::Object(o) => {
                assert_eq!(o.len(), 1);
                assert_eq!(o[0].0, "key");
                assert!(matches!(&o[0].1, JsonValue::String(s) if s == "value"));
            }
            _ => panic!("expected object"),
        }
    }

    #[test]
    fn parse_nested_structure() {
        let json = r#"{"a": [1, {"b": true}], "c": null}"#;
        let value = parse(json).unwrap();
        assert!(matches!(value, JsonValue::Object(_)));
    }

    #[test]
    fn parse_whitespace() {
        let json = "  \t\n\r { \"key\" : \"value\" } ";
        let value = parse(json).unwrap();
        assert!(matches!(value, JsonValue::Object(_)));
    }

    #[test]
    fn parse_utf8_bom() {
        let json = "\u{FEFF}{\"key\": \"value\"}";
        let value = parse(json).unwrap();
        assert!(matches!(value, JsonValue::Object(_)));
    }

    #[test]
    fn parse_empty_input_fails() {
        assert!(parse("").is_err());
    }

    #[test]
    fn parse_invalid_json_fails() {
        assert!(parse("invalid").is_err());
    }

    #[test]
    fn parse_unterminated_string_fails() {
        assert!(parse("\"hello").is_err());
    }

    #[test]
    fn parse_unterminated_array_fails() {
        assert!(parse("[1, 2").is_err());
    }

    #[test]
    fn parse_unterminated_object_fails() {
        assert!(parse("{\"key\": 1").is_err());
    }

    #[test]
    fn parse_missing_colon_fails() {
        assert!(parse("{\"key\" 1}").is_err());
    }

    #[test]
    fn parse_invalid_escape_fails() {
        assert!(parse(r#""\x""#).is_err());
    }

    #[test]
    fn parse_lonely_surrogate_fails() {
        assert!(parse(r#""\uD800""#).is_err());
    }
}
