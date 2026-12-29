//! JSON parser module
//!
//! Implements a recursive descent parser for JSON.

use crate::{Error, Value};
use std::collections::HashMap;

/// Maximum nesting depth for arrays and objects.
const NESTING_LIMIT: usize = 1000;

/// Parse a JSON string into a Value.
pub fn parse(input: &str) -> Result<Value, Error> {
    parse_opts(input, false)
}

/// Parse a JSON string into a Value with options.
pub fn parse_opts(input: &str, require_null_terminated: bool) -> Result<Value, Error> {
    let mut parser = Parser::new(input);
    let result = parser.parse_value();

    if require_null_terminated {
        parser.skip_whitespace();
        if !parser.is_at_end() && parser.peek() != Some(b'\0') {
            return Err(Error::ParseError {
                position: parser.pos,
                message: "Expected null-terminated input".to_string(),
            });
        }
    }

    result
}

struct Parser<'a> {
    input: &'a str,
    bytes: Vec<u8>,
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Parser {
            input,
            bytes: input.as_bytes().to_vec(),
            pos: 0,
            depth: 0,
        }
    }

    fn parse_value(&mut self) -> Result<Value, Error> {
        self.skip_whitespace();

        if self.is_at_end() {
            return Err(Error::ParseError {
                position: self.pos,
                message: "Unexpected end of input".to_string(),
            });
        }

        match self.peek() {
            Some(b'"') => self.parse_string(),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            Some(b't') => self.parse_true(),
            Some(b'f') => self.parse_false(),
            Some(b'n') => self.parse_null(),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            _ => Err(Error::ParseError {
                position: self.pos,
                message: format!("Unexpected character: {:?}", self.peek()),
            }),
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.peek() {
            if c == b' ' || c == b'\n' || c == b'\r' || c == b'\t' {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<u8> {
        if self.is_at_end() {
            return None;
        }
        let c = self.bytes[self.pos];
        self.pos += 1;
        Some(c)
    }

    fn match_str(&mut self, s: &str) -> bool {
        let s_bytes = s.as_bytes();
        if self.pos + s_bytes.len() > self.bytes.len() {
            return false;
        }
        for (i, &b) in s_bytes.iter().enumerate() {
            if self.bytes[self.pos + i] != b {
                return false;
            }
        }
        self.pos += s_bytes.len();
        true
    }

    fn parse_null(&mut self) -> Result<Value, Error> {
        if !self.is_at_end() && self.match_str("null") {
            Ok(Value::Null)
        } else {
            Err(Error::ParseError {
                position: self.pos,
                message: "Expected 'null'".to_string(),
            })
        }
    }

    fn parse_true(&mut self) -> Result<Value, Error> {
        if !self.is_at_end() && self.match_str("true") {
            Ok(Value::Boolean(true))
        } else {
            Err(Error::ParseError {
                position: self.pos,
                message: "Expected 'true'".to_string(),
            })
        }
    }

    fn parse_false(&mut self) -> Result<Value, Error> {
        if !self.is_at_end() && self.match_str("false") {
            Ok(Value::Boolean(false))
        } else {
            Err(Error::ParseError {
                position: self.pos,
                message: "Expected 'false'".to_string(),
            })
        }
    }

    fn parse_number(&mut self) -> Result<Value, Error> {
        let start = self.pos;

        // Optional negative sign
        if self.peek() == Some(b'-') {
            self.advance();
        }

        // Integer part
        if self.peek() == Some(b'0') {
            self.advance();
        } else if self.peek().is_some_and(|c| c.is_ascii_digit() && c != b'0') {
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.advance();
            }
        } else {
            return Err(Error::ParseError {
                position: self.pos,
                message: "Invalid number format".to_string(),
            });
        }

        // Decimal part
        if self.peek() == Some(b'.') {
            self.advance();
            if !self.peek().is_some_and(|c| c.is_ascii_digit()) {
                return Err(Error::ParseError {
                    position: self.pos,
                    message: "Expected digit after decimal point".to_string(),
                });
            }
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.advance();
            }
        }

        // Exponent part
        if self.peek() == Some(b'e') || self.peek() == Some(b'E') {
            self.advance();
            if self.peek() == Some(b'+') || self.peek() == Some(b'-') {
                self.advance();
            }
            if !self.peek().is_some_and(|c| c.is_ascii_digit()) {
                return Err(Error::ParseError {
                    position: self.pos,
                    message: "Expected digit in exponent".to_string(),
                });
            }
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.advance();
            }
        }

        let num_str = &self.input[start..self.pos];
        match num_str.parse::<f64>() {
            Ok(n) => Ok(Value::Number(n)),
            Err(_) => Err(Error::ParseError {
                position: self.pos,
                message: "Invalid number".to_string(),
            }),
        }
    }

    fn parse_string(&mut self) -> Result<Value, Error> {
        if self.advance() != Some(b'"') {
            return Err(Error::ParseError {
                position: self.pos,
                message: "Expected '\"'".to_string(),
            });
        }

        let mut result = String::new();

        loop {
            match self.advance() {
                Some(b'"') => break,
                Some(b'\\') => {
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
                            // Parse unicode escape
                            let codepoint = self.parse_unicode_escape()?;
                            result.push(char::from_u32(codepoint).ok_or_else(|| {
                                Error::ParseError {
                                    position: self.pos,
                                    message: "Invalid unicode codepoint".to_string(),
                                }
                            })?);
                        }
                        Some(c) => {
                            return Err(Error::ParseError {
                                position: self.pos,
                                message: format!("Invalid escape character: {:?}", c as char),
                            });
                        }
                        None => {
                            return Err(Error::ParseError {
                                position: self.pos,
                                message: "Unexpected end of input in string escape".to_string(),
                            });
                        }
                    }
                }
                Some(c) if c < 0x20 => {
                    return Err(Error::ParseError {
                        position: self.pos,
                        message: "Control characters must be escaped".to_string(),
                    });
                }
                Some(c) => {
                    // Encode UTF-8 properly
                    if c < 0x80 {
                        result.push(c as char);
                    } else {
                        // Multi-byte UTF-8 sequence
                        let start = self.pos - 1;
                        result.push_str(std::str::from_utf8(&self.bytes[start..]).unwrap_or("�"));
                    }
                }
                None => {
                    return Err(Error::ParseError {
                        position: self.pos,
                        message: "Unterminated string".to_string(),
                    });
                }
            }
        }

        Ok(Value::String(result))
    }

    fn parse_unicode_escape(&mut self) -> Result<u32, Error> {
        let hex_start = self.pos;
        let mut hex_len = 0;

        while hex_len < 4 && self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
            self.advance();
            hex_len += 1;
        }

        if hex_len != 4 {
            return Err(Error::ParseError {
                position: self.pos,
                message: "Unicode escape requires 4 hex digits".to_string(),
            });
        }

        let hex_str = &self.input[hex_start..self.pos];
        let codepoint = u32::from_str_radix(hex_str, 16).map_err(|_| Error::ParseError {
            position: self.pos,
            message: "Invalid hex digits in unicode escape".to_string(),
        })?;

        // Handle surrogate pairs
        if (0xD800..=0xDBFF).contains(&codepoint) {
            // High surrogate - look for low surrogate
            if self.peek() == Some(b'\\') {
                self.advance();
                if self.peek() == Some(b'u') {
                    self.advance();
                    let low_hex_start = self.pos;
                    let mut low_len = 0;
                    while low_len < 4 && self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                        self.advance();
                        low_len += 1;
                    }

                    if low_len == 4 {
                        let low_hex_str = &self.input[low_hex_start..self.pos];
                        let low = u32::from_str_radix(low_hex_str, 16).unwrap();

                        if (0xDC00..=0xDFFF).contains(&low) {
                            // Valid surrogate pair
                            return Ok((0x10000 + ((codepoint & 0x3FF) << 10)) | (low & 0x3FF));
                        }
                    }
                }
            }
            return Err(Error::ParseError {
                position: self.pos,
                message: "Invalid surrogate pair".to_string(),
            });
        }

        Ok(codepoint)
    }

    fn parse_array(&mut self) -> Result<Value, Error> {
        if self.advance() != Some(b'[') {
            return Err(Error::ParseError {
                position: self.pos,
                message: "Expected '['".to_string(),
            });
        }

        self.skip_whitespace();

        // Empty array
        if self.peek() == Some(b']') {
            self.advance();
            return Ok(Value::Array(Vec::new()));
        }

        self.depth += 1;
        if self.depth > NESTING_LIMIT {
            return Err(Error::ParseError {
                position: self.pos,
                message: "Nesting limit exceeded".to_string(),
            });
        }

        let mut elements = Vec::new();

        loop {
            let value = self.parse_value()?;
            elements.push(value);

            self.skip_whitespace();

            if self.peek() == Some(b']') {
                self.advance();
                self.depth -= 1;
                break;
            }

            if self.peek() != Some(b',') {
                return Err(Error::ParseError {
                    position: self.pos,
                    message: "Expected ',' or ']'".to_string(),
                });
            }

            self.advance();
            self.skip_whitespace();

            // Check for trailing comma (not valid in standard JSON)
            if self.peek() == Some(b']') {
                self.advance();
                self.depth -= 1;
                break;
            }
        }

        Ok(Value::Array(elements))
    }

    fn parse_object(&mut self) -> Result<Value, Error> {
        if self.advance() != Some(b'{') {
            return Err(Error::ParseError {
                position: self.pos,
                message: "Expected '{'".to_string(),
            });
        }

        self.skip_whitespace();

        // Empty object
        if self.peek() == Some(b'}') {
            self.advance();
            return Ok(Value::Object(HashMap::new()));
        }

        self.depth += 1;
        if self.depth > NESTING_LIMIT {
            return Err(Error::ParseError {
                position: self.pos,
                message: "Nesting limit exceeded".to_string(),
            });
        }

        let mut map = HashMap::new();

        loop {
            self.skip_whitespace();

            // Parse key
            let key = self.parse_string()?;
            let key_str = match key {
                Value::String(s) => s,
                _ => {
                    return Err(Error::ParseError {
                        position: self.pos,
                        message: "Object key must be string".to_string(),
                    })
                }
            };

            self.skip_whitespace();

            if self.peek() != Some(b':') {
                return Err(Error::ParseError {
                    position: self.pos,
                    message: "Expected ':' after object key".to_string(),
                });
            }

            self.advance();
            self.skip_whitespace();

            let value = self.parse_value()?;

            map.insert(key_str, value);

            self.skip_whitespace();

            if self.peek() == Some(b'}') {
                self.advance();
                self.depth -= 1;
                break;
            }

            if self.peek() != Some(b',') {
                return Err(Error::ParseError {
                    position: self.pos,
                    message: "Expected ',' or '}'".to_string(),
                });
            }

            self.advance();
        }

        Ok(Value::Object(map))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_null() {
        let v = crate::parse("null").unwrap();
        assert!(v.is_null());
    }

    #[test]
    fn test_parse_true() {
        let v = crate::parse("true").unwrap();
        assert!(v.is_boolean());
        assert_eq!(v.as_bool(), Some(true));
    }

    #[test]
    fn test_parse_false() {
        let v = crate::parse("false").unwrap();
        assert!(v.is_boolean());
        assert_eq!(v.as_bool(), Some(false));
    }

    #[test]
    fn test_parse_integer() {
        let v = crate::parse("42").unwrap();
        assert_eq!(v.as_f64(), Some(42.0));
    }

    #[test]
    fn test_parse_negative() {
        let v = crate::parse("-42").unwrap();
        assert_eq!(v.as_f64(), Some(-42.0));
    }

    #[test]
    fn test_parse_float() {
        let v = crate::parse("3.14159").unwrap();
        assert_eq!(v.as_f64(), Some(3.14159));
    }

    #[test]
    fn test_parse_exponent() {
        let v = crate::parse("1e10").unwrap();
        assert_eq!(v.as_f64(), Some(1e10));
    }

    #[test]
    fn test_parse_string_empty() {
        let v = crate::parse(r#""""#).unwrap();
        assert_eq!(v.as_str(), Some(""));
    }

    #[test]
    fn test_parse_string_simple() {
        let v = crate::parse(r#""hello""#).unwrap();
        assert_eq!(v.as_str(), Some("hello"));
    }

    #[test]
    fn test_parse_string_escape() {
        let v = crate::parse(r#""hello\nworld""#).unwrap();
        assert_eq!(v.as_str(), Some("hello\nworld"));
    }

    #[test]
    fn test_parse_string_unicode_simple() {
        let v = crate::parse(r#""\u0041""#).unwrap();
        assert_eq!(v.as_str(), Some("A"));
    }

    #[test]
    fn test_parse_string_unicode_surrogate_pair() {
        // 😀 emoji is U+1F600, which is a surrogate pair
        let v = crate::parse(r#""\uD83D\uDE00""#).unwrap();
        assert_eq!(v.as_str(), Some("😀"));
    }

    #[test]
    fn test_parse_array_empty() {
        let v = crate::parse("[]").unwrap();
        assert!(v.is_array());
        assert_eq!(v.get_array_size(), Some(0));
    }

    #[test]
    fn test_parse_array_simple() {
        let v = crate::parse("[1, 2, 3]").unwrap();
        assert!(v.is_array());
        let arr = v.as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0].as_f64(), Some(1.0));
        assert_eq!(arr[1].as_f64(), Some(2.0));
        assert_eq!(arr[2].as_f64(), Some(3.0));
    }

    #[test]
    fn test_parse_object_empty() {
        let v = crate::parse("{}").unwrap();
        assert!(v.is_object());
    }

    #[test]
    fn test_parse_object_simple() {
        let v = crate::parse(r#"{"name":"Alice"}"#).unwrap();
        assert!(v.is_object());
        let obj = v.as_object().unwrap();
        assert_eq!(obj.len(), 1);
        assert_eq!(obj.get("name").unwrap().as_str(), Some("Alice"));
    }

    #[test]
    fn test_parse_nested() {
        let json = r#"{"arr":[1,"two",{"nested":true}]}"#;
        let v = crate::parse(json).unwrap();
        assert!(v.is_object());

        let arr = v
            .as_object()
            .unwrap()
            .get("arr")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(arr.len(), 3);

        let nested = arr[2].as_object().unwrap();
        assert!(nested.get("nested").unwrap().is_boolean());
    }

    #[test]
    fn test_whitespace_skipping() {
        let json = "  \n\t  42  \n\t  ";
        let v = crate::parse(json).unwrap();
        assert_eq!(v.as_f64(), Some(42.0));
    }
}
