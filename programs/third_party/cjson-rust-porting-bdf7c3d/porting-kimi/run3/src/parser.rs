//! JSON parser (recursive descent, matching cJSON semantics).

use crate::{Error, Value, NESTING_LIMIT};

/// Options controlling parser behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ParseOptions {
    /// If `true`, the parser requires the input to end after the parsed
    /// value (ignoring trailing whitespace).
    pub require_null_terminated: bool,
}

/// Parse a JSON string into a [`Value`].
///
/// # Errors
///
/// Returns an error if the input is not valid JSON.
pub fn parse(input: &str) -> Result<Value, Error> {
    parse_with_opts(input, ParseOptions::default())
}

/// Parse a JSON string with options.
///
/// # Errors
///
/// Returns an error if the input is not valid JSON under the given options.
pub fn parse_with_opts(input: &str, options: ParseOptions) -> Result<Value, Error> {
    if input.is_empty() {
        return Err(Error::EmptyInput);
    }

    let mut ctx = ParseContext::new(input);
    ctx.skip_bom();
    ctx.skip_whitespace();

    let value = ctx.parse_value(0)?;
    ctx.skip_whitespace();

    if options.require_null_terminated && !ctx.is_at_end() {
        return Err(Error::TrailingData {
            position: ctx.position,
        });
    }

    Ok(value)
}

struct ParseContext<'a> {
    input: &'a str,
    bytes: &'a [u8],
    position: usize,
    length: usize,
}

impl<'a> ParseContext<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            bytes: input.as_bytes(),
            position: 0,
            length: input.len(),
        }
    }

    fn is_at_end(&self) -> bool {
        self.position >= self.length
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.position).copied()
    }

    fn advance(&mut self) -> Option<u8> {
        let ch = self.peek()?;
        self.position += 1;
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch <= b' ' {
                self.position += 1;
            } else {
                break;
            }
        }
    }

    fn skip_bom(&mut self) {
        if self.bytes.starts_with(b"\xEF\xBB\xBF") {
            self.position += 3;
        }
    }

    fn expect(&mut self, ch: u8) -> Result<(), Error> {
        if self.peek() == Some(ch) {
            self.position += 1;
            Ok(())
        } else {
            Err(Error::Syntax {
                position: self.position,
                message: "unexpected character",
            })
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > NESTING_LIMIT {
            return Err(Error::TooDeeplyNested);
        }

        self.skip_whitespace();

        match self.peek() {
            None => Err(Error::Syntax {
                position: self.position,
                message: "unexpected end of input",
            }),
            Some(b'n') => self.parse_literal("null", Value::Null),
            Some(b'f') => self.parse_literal("false", Value::Bool(false)),
            Some(b't') => self.parse_literal("true", Value::Bool(true)),
            Some(b'"') => self.parse_string(),
            Some(b'-') | Some(b'0'..=b'9') | Some(b'+') => self.parse_number(),
            Some(b'[') => self.parse_array(depth),
            Some(b'{') => self.parse_object(depth),
            Some(_) => Err(Error::Syntax {
                position: self.position,
                message: "unexpected character",
            }),
        }
    }

    fn parse_literal(&mut self, literal: &str, value: Value) -> Result<Value, Error> {
        let end = self.position + literal.len();
        if end > self.length || &self.input[self.position..end] != literal {
            return Err(Error::Syntax {
                position: self.position,
                message: "invalid literal",
            });
        }
        self.position = end;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Value, Error> {
        let start = self.position;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() || ch == b'+' || ch == b'-' || ch == b'e' || ch == b'E' || ch == b'.' {
                self.position += 1;
            } else {
                break;
            }
        }

        let number_str = &self.input[start..self.position];
        match number_str.parse::<f64>() {
            Ok(n) if number_str != "-" && number_str != "+" && number_str != "." => Ok(Value::Number(n)),
            _ => Err(Error::InvalidNumber { position: start }),
        }
    }

    fn parse_string(&mut self) -> Result<Value, Error> {
        self.expect(b'"')?;

        let mut result = String::new();
        let mut chunk_start = self.position;

        loop {
            match self.peek() {
                None => {
                    return Err(Error::Syntax {
                        position: self.position,
                        message: "unterminated string",
                    });
                }
                Some(b'"') => {
                    result.push_str(&self.input[chunk_start..self.position]);
                    self.position += 1;
                    break;
                }
                Some(b'\\') => {
                    result.push_str(&self.input[chunk_start..self.position]);
                    self.position += 1; // skip backslash
                    let escape_start = self.position;
                    match self.advance() {
                        Some(b'"') => result.push('"'),
                        Some(b'\\') => result.push('\\'),
                        Some(b'/') => result.push('/'),
                        Some(b'b') => result.push('\u{0008}'),
                        Some(b'f') => result.push('\u{000C}'),
                        Some(b'n') => result.push('\n'),
                        Some(b'r') => result.push('\r'),
                        Some(b't') => result.push('\t'),
                        Some(b'u') => {
                            let codepoint = self.parse_utf16_escape()?;
                            if let Some(c) = char::from_u32(codepoint) {
                                result.push(c);
                            } else {
                                return Err(Error::InvalidUnicode {
                                    position: escape_start,
                                });
                            }
                        }
                        _ => {
                            return Err(Error::InvalidEscape {
                                position: escape_start,
                            });
                        }
                    }
                    chunk_start = self.position;
                }
                Some(_) => {
                    self.position += 1;
                }
            }
        }

        Ok(Value::String(result))
    }

    fn parse_utf16_escape(&mut self) -> Result<u32, Error> {
        let start = self.position;
        let first = self.parse_hex4()?;

        // Lone low surrogate is invalid.
        if (0xDC00..=0xDFFF).contains(&first) {
            return Err(Error::InvalidUnicode { position: start });
        }

        // Not a surrogate: single codepoint.
        if !(0xD800..=0xDBFF).contains(&first) {
            return Ok(first);
        }

        // High surrogate: must be followed by low surrogate.
        if self.peek() != Some(b'\\') {
            return Err(Error::InvalidUnicode { position: start });
        }
        self.position += 1;
        if self.peek() != Some(b'u') {
            return Err(Error::InvalidUnicode { position: start });
        }
        self.position += 1;

        let second = self.parse_hex4()?;
        if !(0xDC00..=0xDFFF).contains(&second) {
            return Err(Error::InvalidUnicode { position: start });
        }

        let codepoint = 0x10000 + (((first & 0x3FF) << 10) | (second & 0x3FF));
        Ok(codepoint)
    }

    fn parse_hex4(&mut self) -> Result<u32, Error> {
        let start = self.position;
        if self.position + 4 > self.length {
            return Err(Error::InvalidUnicode { position: start });
        }

        let mut value = 0u32;
        for i in 0..4 {
            let ch = self.bytes[self.position + i];
            let digit = match ch {
                b'0'..=b'9' => ch - b'0',
                b'a'..=b'f' => ch - b'a' + 10,
                b'A'..=b'F' => ch - b'A' + 10,
                _ => return Err(Error::InvalidUnicode { position: start }),
            };
            value = (value << 4) | u32::from(digit);
        }
        self.position += 4;
        Ok(value)
    }

    fn parse_array(&mut self, depth: usize) -> Result<Value, Error> {
        self.expect(b'[')?;
        self.skip_whitespace();

        let mut items = Vec::new();

        if self.peek() == Some(b']') {
            self.position += 1;
            return Ok(Value::Array(items));
        }

        loop {
            let value = self.parse_value(depth + 1)?;
            items.push(value);
            self.skip_whitespace();

            match self.peek() {
                Some(b',') => {
                    self.position += 1;
                    self.skip_whitespace();
                }
                Some(b']') => {
                    self.position += 1;
                    break;
                }
                _ => {
                    return Err(Error::Syntax {
                        position: self.position,
                        message: "expected ',' or ']' in array",
                    });
                }
            }
        }

        Ok(Value::Array(items))
    }

    fn parse_object(&mut self, depth: usize) -> Result<Value, Error> {
        self.expect(b'{')?;
        self.skip_whitespace();

        let mut members = Vec::new();

        if self.peek() == Some(b'}') {
            self.position += 1;
            return Ok(Value::Object(members));
        }

        loop {
            self.skip_whitespace();
            let key = match self.parse_value(depth + 1)? {
                Value::String(s) => s,
                _ => {
                    return Err(Error::Syntax {
                        position: self.position,
                        message: "object key must be a string",
                    });
                }
            };

            self.skip_whitespace();
            self.expect(b':')?;
            self.skip_whitespace();

            let value = self.parse_value(depth + 1)?;
            members.push((key, value));

            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.position += 1;
                    self.skip_whitespace();
                }
                Some(b'}') => {
                    self.position += 1;
                    break;
                }
                _ => {
                    return Err(Error::Syntax {
                        position: self.position,
                        message: "expected ',' or '}' in object",
                    });
                }
            }
        }

        Ok(Value::Object(members))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_primitives() {
        assert_eq!(parse("null").unwrap(), Value::Null);
        assert_eq!(parse("true").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
        assert_eq!(parse("123").unwrap(), Value::Number(123.0));
        assert_eq!(parse("-2.5").unwrap(), Value::Number(-2.5));
        assert_eq!(parse("\"hello\"").unwrap(), Value::String("hello".to_owned()));
    }

    #[test]
    fn parse_collection() {
        let v = parse(r#"[1, "two", true, null]"#).unwrap();
        assert_eq!(v.len(), 4);

        let v = parse(r#"{"a": 1, "b": [2, 3]}"#).unwrap();
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn parse_unicode() {
        let v = parse(r#""\u0041\u0042""#).unwrap();
        assert_eq!(v, Value::String("AB".to_owned()));

        let v = parse(r#""\uD83D\uDE00""#).unwrap();
        assert_eq!(v, Value::String("\u{1F600}".to_owned()));
    }

    #[test]
    fn parse_whitespace() {
        let v = parse("  \n\t null  ").unwrap();
        assert_eq!(v, Value::Null);
    }

    #[test]
    fn parse_bom() {
        let v = parse("\u{FEFF}true").unwrap();
        assert_eq!(v, Value::Bool(true));
    }

    #[test]
    fn parse_errors() {
        assert!(parse("").is_err());
        assert!(parse("nul").is_err());
        assert!(parse("\"unterminated").is_err());
        assert!(parse("[1, 2").is_err());
        assert!(parse(r#"{"a"}"#).is_err());
    }

    #[test]
    fn require_null_terminated() {
        let opts = ParseOptions {
            require_null_terminated: true,
        };
        assert!(parse_with_opts("null", opts).is_ok());
        assert!(parse_with_opts("null ", opts).is_ok());
        assert!(parse_with_opts("nullx", opts).is_err());
    }
}
