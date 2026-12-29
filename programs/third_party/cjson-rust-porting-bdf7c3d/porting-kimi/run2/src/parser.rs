//! JSON parser (recursive descent).

use crate::{Error, Value, NESTING_LIMIT};

/// Parse a JSON string into a [`Value`].
///
/// Allows trailing whitespace and extra content after the JSON value.
pub fn parse(input: &str) -> Result<Value, Error> {
    let mut p = Parser::new(input);
    p.skip_bom();
    p.skip_whitespace();
    let value = p.parse_value(0)?;
    p.skip_whitespace();
    Ok(value)
}

/// Parse a JSON string with options.
///
/// If `require_null_terminated` is `true`, the input must end after the JSON
/// value (apart from optional trailing whitespace).
pub fn parse_with_opts(input: &str, require_null_terminated: bool) -> Result<Value, Error> {
    let mut p = Parser::new(input);
    p.skip_bom();
    p.skip_whitespace();
    let value = p.parse_value(0)?;
    p.skip_whitespace();
    if require_null_terminated && !p.is_at_end() {
        return Err(p.error("trailing data after JSON value".to_owned()));
    }
    Ok(value)
}

struct Parser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Parser {
            input,
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.bytes.get(self.pos + offset).copied()
    }

    fn advance(&mut self) -> Option<u8> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn expect(&mut self, expected: u8) -> Result<(), Error> {
        match self.advance() {
            Some(ch) if ch == expected => Ok(()),
            _ => Err(self.error(format!("expected '{}'", expected as char))),
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.peek() {
            if ch <= b' ' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn skip_bom(&mut self) {
        if self.bytes.starts_with(b"\xEF\xBB\xBF") {
            self.pos += 3;
        }
    }

    fn error(&self, message: String) -> Error {
        Error::InvalidSyntax {
            position: self.pos,
            message,
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, Error> {
        if depth > NESTING_LIMIT {
            return Err(Error::TooDeeplyNested);
        }

        self.skip_whitespace();
        if self.is_at_end() {
            return Err(Error::UnexpectedEnd);
        }

        match self.peek().unwrap() {
            b'n' => self.parse_literal("null", Value::Null),
            b'f' => self.parse_literal("false", Value::Bool(false)),
            b't' => self.parse_literal("true", Value::Bool(true)),
            b'"' => self.parse_string(),
            b'-' | b'0'..=b'9' => self.parse_number(),
            b'[' => self.parse_array(depth),
            b'{' => self.parse_object(depth),
            ch => Err(self.error(format!("unexpected character '{}'", ch as char))),
        }
    }

    fn parse_literal(&mut self, literal: &str, value: Value) -> Result<Value, Error> {
        let end = self.pos + literal.len();
        if end > self.bytes.len() || &self.input[self.pos..end] != literal {
            return Err(self.error(format!("expected '{}'", literal)));
        }
        self.pos = end;
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Value, Error> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }

        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while let Some(b'0'..=b'9') = self.peek() {
                    self.pos += 1;
                }
            }
            _ => return Err(self.error("invalid number".to_owned())),
        }

        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(self.error("invalid number: missing fractional digits".to_owned()));
            }
        }

        if let Some(b'e' | b'E') = self.peek() {
            self.pos += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(self.error("invalid number: missing exponent digits".to_owned()));
            }
        }

        let number_str = &self.input[start..self.pos];
        match number_str.parse::<f64>() {
            Ok(n) => Ok(Value::Number(n)),
            Err(_) => Err(Error::InvalidNumber),
        }
    }

    fn parse_string(&mut self) -> Result<Value, Error> {
        self.expect(b'"')?;
        let mut result = Vec::new();

        loop {
            if self.is_at_end() {
                return Err(Error::UnexpectedEnd);
            }
            let ch = self.advance().unwrap();
            match ch {
                b'"' => break,
                b'\\' => {
                    if self.is_at_end() {
                        return Err(Error::UnexpectedEnd);
                    }
                    let escape = self.advance().unwrap();
                    match escape {
                        b'"' => result.push(b'"'),
                        b'\\' => result.push(b'\\'),
                        b'/' => result.push(b'/'),
                        b'b' => result.push(0x08),
                        b'f' => result.push(0x0C),
                        b'n' => result.push(b'\n'),
                        b'r' => result.push(b'\r'),
                        b't' => result.push(b'\t'),
                        b'u' => {
                            let codepoint = self.parse_unicode_escape()?;
                            push_utf8(&mut result, codepoint)?;
                        }
                        _ => return Err(Error::InvalidEscape),
                    }
                }
                c if c < 0x20 => {
                    return Err(self.error("unescaped control character".to_owned()));
                }
                c => {
                    // Append raw UTF-8 bytes from the input unchanged.
                    result.push(c);
                }
            }
        }

        match String::from_utf8(result) {
            Ok(s) => Ok(Value::String(s)),
            Err(_) => Err(Error::InvalidUnicode),
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<u32, Error> {
        let first = self.parse_hex4()?;

        // Surrogate pair.
        if (0xD800..=0xDBFF).contains(&first) {
            if self.peek() != Some(b'\\') || self.peek_at(1) != Some(b'u') {
                return Err(Error::InvalidSurrogatePair);
            }
            self.pos += 2;
            let second = self.parse_hex4()?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err(Error::InvalidSurrogatePair);
            }
            let codepoint = 0x10000 + (((first & 0x3FF) << 10) | (second & 0x3FF));
            return Ok(codepoint);
        }

        if (0xDC00..=0xDFFF).contains(&first) {
            return Err(Error::InvalidUnicode);
        }

        Ok(first)
    }

    fn parse_hex4(&mut self) -> Result<u32, Error> {
        let mut value = 0u32;
        for _ in 0..4 {
            if self.is_at_end() {
                return Err(Error::InvalidUnicode);
            }
            let ch = self.advance().unwrap();
            let digit = match ch {
                b'0'..=b'9' => ch - b'0',
                b'a'..=b'f' => ch - b'a' + 10,
                b'A'..=b'F' => ch - b'A' + 10,
                _ => return Err(Error::InvalidUnicode),
            };
            value = (value << 4) | u32::from(digit);
        }
        Ok(value)
    }

    fn parse_array(&mut self, depth: usize) -> Result<Value, Error> {
        self.expect(b'[')?;
        self.skip_whitespace();

        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }

        loop {
            self.skip_whitespace();
            let value = self.parse_value(depth + 1)?;
            items.push(value);
            self.skip_whitespace();

            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    continue;
                }
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.error("expected ',' or ']'".to_owned())),
            }
        }

        Ok(Value::Array(items))
    }

    fn parse_object(&mut self, depth: usize) -> Result<Value, Error> {
        self.expect(b'{')?;
        self.skip_whitespace();

        let mut items = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(items));
        }

        loop {
            self.skip_whitespace();
            let key = match self.parse_value(depth + 1)? {
                Value::String(s) => s,
                _ => return Err(Error::InvalidObjectKey),
            };

            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(self.error("expected ':'".to_owned()));
            }
            self.pos += 1;

            self.skip_whitespace();
            let value = self.parse_value(depth + 1)?;
            items.push((key, value));
            self.skip_whitespace();

            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    continue;
                }
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.error("expected ',' or '}'".to_owned())),
            }
        }

        Ok(Value::Object(items))
    }
}

fn push_utf8(output: &mut Vec<u8>, codepoint: u32) -> Result<(), Error> {
    if codepoint > 0x10FFFF {
        return Err(Error::InvalidUnicode);
    }
    if let Some(ch) = char::from_u32(codepoint) {
        let mut buf = [0u8; 4];
        output.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
        Ok(())
    } else {
        Err(Error::InvalidUnicode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_null() {
        assert_eq!(parse("null").unwrap(), Value::Null);
    }

    #[test]
    fn parse_bools() {
        assert_eq!(parse("true").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
    }

    #[test]
    fn parse_numbers() {
        assert_eq!(parse("0").unwrap().as_f64(), Some(0.0));
        assert_eq!(parse("-1").unwrap().as_f64(), Some(-1.0));
        assert_eq!(parse("2.5").unwrap().as_f64(), Some(2.5));
        assert_eq!(parse("1e10").unwrap().as_f64(), Some(1e10));
        assert_eq!(parse("-1.5e-2").unwrap().as_f64(), Some(-1.5e-2));
    }

    #[test]
    fn parse_strings() {
        assert_eq!(parse("\"hello\"").unwrap().as_str(), Some("hello"));
        assert_eq!(
            parse("\"\\n\\t\\\"\"").unwrap().as_str(),
            Some("\n\t\"")
        );
        assert_eq!(
            parse("\"\\u0041\\u00e9\"").unwrap().as_str(),
            Some("Aé")
        );
        assert_eq!(
            parse("\"\\uD83D\\uDE00\"").unwrap().as_str(),
            Some("😀")
        );
    }

    #[test]
    fn parse_arrays() {
        let v = parse("[1, 2, 3]").unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v.get_array_item(1).unwrap().as_f64(), Some(2.0));

        let v = parse("[]").unwrap();
        assert!(v.is_array());
        assert!(v.is_empty());
    }

    #[test]
    fn parse_objects() {
        let v = parse(r#"{"a": 1, "b": "two"}"#).unwrap();
        assert_eq!(v.get_object_item("a").unwrap().as_f64(), Some(1.0));
        assert_eq!(v.get_object_item("b").unwrap().as_str(), Some("two"));

        let v = parse("{}").unwrap();
        assert!(v.is_object());
        assert!(v.is_empty());
    }

    #[test]
    fn parse_bom() {
        let v = parse("\u{FEFF}null").unwrap();
        assert_eq!(v, Value::Null);
    }

    #[test]
    fn parse_with_opts_requires_end() {
        assert!(parse_with_opts("null trailing", true).is_err());
        assert!(parse_with_opts("null ", true).is_ok());
    }

    #[test]
    fn parse_errors() {
        assert!(parse("").is_err());
        assert!(parse("nul").is_err());
        assert!(parse("1.").is_err());
        assert!(parse("\"unterminated").is_err());
        assert!(parse("{").is_err());
        assert!(parse("[1, 2,").is_err());
        assert!(parse("{1: 2}").is_err());
    }
}
