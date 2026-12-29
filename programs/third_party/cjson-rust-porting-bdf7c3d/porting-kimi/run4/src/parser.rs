//! JSON parser (recursive descent, matching the original cJSON implementation).

use crate::{Number, Value, NESTING_LIMIT};

/// Errors that can occur while parsing JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A syntax error at the given position.
    Syntax { position: usize, message: String },
    /// The input is too deeply nested.
    TooDeeplyNested,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Syntax { position, message } => {
                write!(f, "JSON syntax error at position {position}: {message}")
            }
            Error::TooDeeplyNested => write!(f, "JSON is too deeply nested"),
        }
    }
}

impl std::error::Error for Error {}

/// Options for parsing JSON.
#[derive(Debug, Clone, Copy, Default)]
pub struct ParseOptions {
    /// If `true`, trailing non-whitespace data after the top-level value is an error.
    pub require_null_terminated: bool,
}

/// Parse a JSON string into a `Value`.
///
/// Allows trailing data after the top-level value (matches `cJSON_Parse`).
pub fn parse(input: &str) -> Result<Value, Error> {
    parse_with_opts(input, ParseOptions::default()).map(|(value, _)| value)
}

/// Parse a JSON string with options, returning the parsed value and the byte
/// position of the first character after the parsed value.
pub fn parse_with_opts(input: &str, options: ParseOptions) -> Result<(Value, usize), Error> {
    let mut parser = Parser::new(input);
    parser.skip_bom();
    parser.skip_whitespace();
    let value = parser.parse_value()?;
    parser.skip_whitespace();

    if options.require_null_terminated && parser.pos != parser.input.len() {
        return Err(parser.error("trailing data after JSON value".to_string()));
    }

    Ok((value, parser.pos))
}

struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input: input.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn len(&self) -> usize {
        self.input.len()
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.input.len()
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<u8> {
        let ch = self.peek();
        if ch.is_some() {
            self.pos += 1;
        }
        ch
    }

    fn error(&self, message: String) -> Error {
        Error::Syntax {
            position: self.pos,
            message,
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
        if self.len() >= 3
            && self.input[0] == 0xEF
            && self.input[1] == 0xBB
            && self.input[2] == 0xBF
        {
            self.pos = 3;
        }
    }

    fn parse_value(&mut self) -> Result<Value, Error> {
        self.skip_whitespace();
        if self.is_at_end() {
            return Err(self.error("unexpected end of input".to_string()));
        }

        match self.peek().unwrap() {
            b'n' => self.parse_literal("null", Value::Null),
            b'f' => self.parse_literal("false", Value::Bool(false)),
            b't' => self.parse_literal("true", Value::Bool(true)),
            b'"' => self.parse_string(),
            b'[' => self.parse_array(),
            b'{' => self.parse_object(),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(self.error("unexpected character".to_string())),
        }
    }

    fn parse_literal(&mut self, expected: &str, value: Value) -> Result<Value, Error> {
        let bytes = expected.as_bytes();
        if self.input[self.pos..].starts_with(bytes) {
            self.pos += bytes.len();
            Ok(value)
        } else {
            Err(self.error(format!("expected '{expected}'")))
        }
    }

    fn parse_string(&mut self) -> Result<Value, Error> {
        if self.advance() != Some(b'"') {
            return Err(self.error("expected string".to_string()));
        }

        let mut result = String::new();

        loop {
            if self.is_at_end() {
                return Err(self.error("unterminated string".to_string()));
            }

            let ch = self.advance().unwrap();
            match ch {
                b'"' => break,
                b'\\' => {
                    if self.is_at_end() {
                        return Err(self.error("unterminated escape sequence".to_string()));
                    }
                    match self.advance().unwrap() {
                        b'"' => result.push('"'),
                        b'\\' => result.push('\\'),
                        b'/' => result.push('/'),
                        b'b' => result.push('\u{0008}'),
                        b'f' => result.push('\u{000C}'),
                        b'n' => result.push('\n'),
                        b'r' => result.push('\r'),
                        b't' => result.push('\t'),
                        b'u' => {
                            let codepoint = self.parse_utf16_escape()?;
                            if let Some(c) = char::from_u32(codepoint) {
                                result.push(c);
                            } else {
                                return Err(self.error("invalid unicode codepoint".to_string()));
                            }
                        }
                        _ => return Err(self.error("invalid escape sequence".to_string())),
                    }
                }
                c if c < 0x20 => {
                    return Err(self.error("unescaped control character in string".to_string()));
                }
                _ => {
                    result.push(ch as char);
                }
            }
        }

        Ok(Value::String(result))
    }

    fn parse_utf16_escape(&mut self) -> Result<u32, Error> {
        let first = self.parse_hex4()?;

        if !(0xD800..=0xDFFF).contains(&first) {
            return Ok(first);
        }

        if first > 0xDBFF {
            // Lone low surrogate.
            return Err(self.error("invalid UTF-16 surrogate".to_string()));
        }

        // Expect a second escape sequence for the low surrogate.
        if self.advance() != Some(b'\\') || self.advance() != Some(b'u') {
            return Err(self.error("expected low surrogate".to_string()));
        }
        let second = self.parse_hex4()?;
        if !(0xDC00..=0xDFFF).contains(&second) {
            return Err(self.error("invalid UTF-16 low surrogate".to_string()));
        }

        let codepoint = 0x10000 + (((first & 0x3FF) << 10) | (second & 0x3FF));
        Ok(codepoint)
    }

    fn parse_hex4(&mut self) -> Result<u32, Error> {
        let mut value = 0u32;
        for _ in 0..4 {
            if self.is_at_end() {
                return Err(self.error("expected hex digit".to_string()));
            }
            let ch = self.advance().unwrap();
            let digit = match ch {
                b'0'..=b'9' => ch - b'0',
                b'A'..=b'F' => ch - b'A' + 10,
                b'a'..=b'f' => ch - b'a' + 10,
                _ => return Err(self.error("invalid hex digit".to_string())),
            };
            value = (value << 4) | u32::from(digit);
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<Value, Error> {
        let start = self.pos;

        while !self.is_at_end() {
            match self.peek().unwrap() {
                b'0'..=b'9' | b'+' | b'-' | b'e' | b'E' | b'.' => {
                    self.pos += 1;
                }
                _ => break,
            }
        }

        let number_str = std::str::from_utf8(&self.input[start..self.pos])
            .map_err(|_| self.error("invalid UTF-8 in number".to_string()))?;

        // Try to parse the longest valid float prefix, mirroring cJSON's strtod behavior.
        let mut end = number_str.len();
        while end > 0 {
            if let Ok(value) = number_str[..end].parse::<f64>() {
                self.pos = start + end;
                return Ok(Value::Number(Number::new(value)));
            }
            end -= 1;
        }

        Err(self.error(format!("invalid number '{number_str}'")))
    }

    fn parse_array(&mut self) -> Result<Value, Error> {
        if self.depth >= NESTING_LIMIT {
            return Err(Error::TooDeeplyNested);
        }

        if self.advance() != Some(b'[') {
            return Err(self.error("expected array".to_string()));
        }

        self.depth += 1;
        let mut items = Vec::new();

        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.advance();
            self.depth -= 1;
            return Ok(Value::Array(items));
        }

        loop {
            self.skip_whitespace();
            items.push(self.parse_value()?);
            self.skip_whitespace();

            match self.peek() {
                Some(b',') => {
                    self.advance();
                    continue;
                }
                Some(b']') => {
                    self.advance();
                    break;
                }
                _ => {
                    self.depth -= 1;
                    return Err(self.error("expected ',' or ']' in array".to_string()));
                }
            }
        }

        self.depth -= 1;
        Ok(Value::Array(items))
    }

    fn parse_object(&mut self) -> Result<Value, Error> {
        if self.depth >= NESTING_LIMIT {
            return Err(Error::TooDeeplyNested);
        }

        if self.advance() != Some(b'{') {
            return Err(self.error("expected object".to_string()));
        }

        self.depth += 1;
        let mut items = Vec::new();

        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.advance();
            self.depth -= 1;
            return Ok(Value::Object(items));
        }

        loop {
            self.skip_whitespace();

            let key = match self.parse_value()? {
                Value::String(s) => s,
                _ => return Err(self.error("object key must be a string".to_string())),
            };

            self.skip_whitespace();
            if self.advance() != Some(b':') {
                return Err(self.error("expected ':' after object key".to_string()));
            }

            self.skip_whitespace();
            let value = self.parse_value()?;
            items.push((key, value));

            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.advance();
                    continue;
                }
                Some(b'}') => {
                    self.advance();
                    break;
                }
                _ => {
                    self.depth -= 1;
                    return Err(self.error("expected ',' or '}' in object".to_string()));
                }
            }
        }

        self.depth -= 1;
        Ok(Value::Object(items))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_types() {
        assert_eq!(parse("null").unwrap(), Value::Null);
        assert_eq!(parse("true").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
        assert_eq!(parse("123").unwrap(), Value::Number(Number::new(123.0)));
        assert_eq!(
            parse("\"hello\"").unwrap(),
            Value::String("hello".to_string())
        );
        assert_eq!(parse("[]").unwrap(), Value::Array(Vec::new()));
        assert_eq!(parse("{}").unwrap(), Value::Object(Vec::new()));
    }

    #[test]
    fn parse_nested() {
        let v = parse(r#"{"a": [1, 2, {"b": "c"}]}"#).unwrap();
        assert!(v.is_object());
        let arr = v.get_object_item("a").unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0].as_f64(), Some(1.0));
        assert_eq!(arr[2]["b"].as_str(), Some("c"));
    }

    #[test]
    fn parse_string_escapes() {
        let v = parse("\"hello\\nworld\"").unwrap();
        assert_eq!(v.as_str(), Some("hello\nworld"));
    }

    #[test]
    fn parse_unicode() {
        let v = parse("\"\\u0041\\u0042\"").unwrap();
        assert_eq!(v.as_str(), Some("AB"));

        let v = parse("\"\\uD83D\\uDE00\"").unwrap();
        assert_eq!(v.as_str(), Some("😀"));
    }

    #[test]
    fn parse_bom() {
        let v = parse("\u{FEFF}null").unwrap();
        assert_eq!(v, Value::Null);
    }

    #[test]
    fn parse_numbers() {
        assert_eq!(parse("-1.5").unwrap().as_f64(), Some(-1.5));
        assert_eq!(parse("1e10").unwrap().as_f64(), Some(1e10));
        assert_eq!(parse("1.2e-3").unwrap().as_f64(), Some(1.2e-3));
        assert_eq!(parse("1e").unwrap().as_f64(), Some(1.0));
    }

    #[test]
    fn parse_errors() {
        assert!(parse("").is_err());
        assert!(parse("{").is_err());
        assert!(parse("[1,]").is_err());
        assert!(parse("{\"a\"}").is_err());
        assert!(parse("undefined").is_err());
    }
}
