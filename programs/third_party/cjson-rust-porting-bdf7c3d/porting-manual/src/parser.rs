use crate::{Error, JsonValue, Result};

pub struct Parser<'a> {
    input: &'a [u8],
    pos: usize,
    depth: usize,
    max_depth: usize, // default 1000 (CJSON_NESTING_LIMIT nel C)
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        Parser {
            input,
            pos: 0,
            depth: 0,
            max_depth: 1000,
        }
    }

    pub fn parse(input: &str) -> Result<JsonValue> {
        let bytes = input.as_bytes();
        Self::parse_with_length(bytes, bytes.len())
    }

    pub fn parse_with_length(input: &[u8], length: usize) -> Result<JsonValue> {
        let truncated = &input[..length.min(input.len())];
        let mut parser = Parser::new(truncated);
        parser.skip_bom();
        parser.skip_whitespace();
        let value = parser.parse_value()?;
        Ok(value)
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn advance(&mut self) {
        self.pos += 1;
    }

    fn skip_whitespace(&mut self) {
        while self.pos < self.input.len() {
            if let Some(b) = self.peek()
                && b <= 32 {
                    self.pos += 1;
                    continue;
                }
            break;
        }
    }

    fn skip_bom(&mut self) {
        if self.input.get(..3) == Some(&[0xEF, 0xBB, 0xBF]) {
            self.pos += 3;
        }
    }

    fn error(&self, message: &str) -> Error {
        Error::ParseError {
            position: self.pos,
            message: message.to_string(),
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue> {
        match self.peek() {
            Some(b'n') => self.parse_null(),
            Some(b'f') => self.parse_false(),
            Some(b't') => self.parse_true(),
            Some(b'"') => Ok(JsonValue::String(self.parse_string()?)),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(b'[') => Ok(JsonValue::Array(self.parse_array()?)),
            Some(b'{') => Ok(JsonValue::Object(self.parse_object()?)),
            Some(_) => Err(self.error("unexpected character")),
            None => Err(self.error("unexpected end of input")),
        }
    }

    fn parse_null(&mut self) -> Result<JsonValue> {
        if self.input[self.pos..].starts_with(b"null") {
            self.pos += 4;
            Ok(JsonValue::Null)
        } else {
            Err(self.error("expected null"))
        }
    }

    fn parse_true(&mut self) -> Result<JsonValue> {
        if self.input[self.pos..].starts_with(b"true") {
            self.pos += 4;
            Ok(JsonValue::Bool(true))
        } else {
            Err(self.error("expected true"))
        }
    }

    fn parse_false(&mut self) -> Result<JsonValue> {
        if self.input[self.pos..].starts_with(b"false") {
            self.pos += 5;
            Ok(JsonValue::Bool(false))
        } else {
            Err(self.error("expected false"))
        }
    }

    fn parse_number(&mut self) -> Result<JsonValue> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            match b {
                b'0'..=b'9' | b'+' | b'-' | b'e' | b'E' | b'.' => self.advance(),
                _ => break,
            }
        }
        let end = self.pos;
        if start == end {
            return Err(self.error("invalid number"));
        }
        let s = std::str::from_utf8(&self.input[start..self.pos])
            .map_err(|_| self.error("invalid number"))?;
        let f = s.parse::<f64>().map_err(|_| self.error("invalid number"))?;
        if !f.is_finite() {
            return Err(self.error("number out of range"));
        }
        Ok(JsonValue::Number(f))
    }

    fn parse_string(&mut self) -> Result<String> {
        // verifico e consumo la " iniziale
        if self.peek() != Some(b'"') {
            return Err(self.error("expected '\"'"));
        }
        self.advance();
        let mut result: Vec<u8> = Vec::new();

        loop {
            match self.peek() {
                None => return Err(self.error("unterminated string")),
                Some(b'"') => {
                    self.advance();
                    return String::from_utf8(result)
                        .map_err(|_| self.error("invalid UTF-8 in string"));
                }
                Some(b'\\') => {
                    self.advance(); // skip backslash
                    match self.peek() {
                        Some(b'b') => {
                            result.push(0x08);
                            self.advance();
                        }
                        Some(b'f') => {
                            result.push(0x0C);
                            self.advance();
                        }
                        Some(b'n') => {
                            result.push(b'\n');
                            self.advance();
                        }
                        Some(b'r') => {
                            result.push(b'\r');
                            self.advance();
                        }
                        Some(b't') => {
                            result.push(b'\t');
                            self.advance();
                        }
                        Some(b'"') => {
                            result.push(b'"');
                            self.advance();
                        }
                        Some(b'\\') => {
                            result.push(b'\\');
                            self.advance();
                        }
                        Some(b'/') => {
                            result.push(b'/');
                            self.advance();
                        }
                        Some(b'u') => {
                            self.advance(); // skip 'u'
                            let cp = self.parse_utf16_escape()?;
                            let mut buf = [0u8; 4];
                            let encoded = cp.encode_utf8(&mut buf);
                            result.extend_from_slice(encoded.as_bytes());
                        }
                        _ => return Err(self.error("invalid escape sequence")),
                    }
                }
                Some(byte) => {
                    result.push(byte);
                    self.advance();
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16> {
        if self.pos + 4 > self.input.len() {
            return Err(self.error("invalid hex"));
        }
        // Validate all 4 bytes are hex digits (from_str_radix accepts '+' prefix)
        for &b in &self.input[self.pos..self.pos + 4] {
            if !b.is_ascii_hexdigit() {
                return Err(self.error("invalid hex"));
            }
        }
        let hex_str = std::str::from_utf8(&self.input[self.pos..self.pos + 4])
            .map_err(|_| self.error("invalid hex"))?;
        let value = u16::from_str_radix(hex_str, 16).map_err(|_| self.error("invalid hex"))?;
        self.pos += 4;
        Ok(value)
    }

    fn parse_utf16_escape(&mut self) -> Result<char> {
        let first = self.parse_hex4()?;

        // Lone low surrogate -> errore
        if (0xDC00..=0xDFFF).contains(&first) {
            return Err(self.error("unexpected low surrogate"));
        }

        // High surrogate -> aspetta la seconda meta'
        if (0xD800..=0xDBFF).contains(&first) {
            // Deve seguire \u
            if self.peek() != Some(b'\\') {
                return Err(self.error("expected surrogate pair"));
            }
            self.advance();
            if self.peek() != Some(b'u') {
                return Err(self.error("expected surrogate pair"));
            }
            self.advance();

            let second = self.parse_hex4()?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err(self.error("invalid low surrogate"));
            }

            let codepoint = 0x10000 + (((first as u32 & 0x3FF) << 10) | (second as u32 & 0x3FF));
            return char::from_u32(codepoint).ok_or_else(|| self.error("invalid codepoint"));
        }

        // BMP character
        char::from_u32(first as u32).ok_or_else(|| self.error("invalid codepoint"))
    }

    fn parse_array(&mut self) -> Result<Vec<JsonValue>> {
        self.depth += 1;
        if self.depth > self.max_depth {
            return Err(self.error("nesting too deep"));
        }
        self.advance(); //skip [
        self.skip_whitespace();

        if self.peek() == Some(b']') {
            self.advance();
            self.depth -= 1;
            return Ok(Vec::new());
        }

        let mut items = Vec::new();
        loop {
            self.skip_whitespace();
            items.push(self.parse_value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.advance(),
                Some(b']') => {
                    self.advance();
                    break;
                }
                _ => return Err(self.error("expected ',' or ']'")),
            }
        }

        self.depth -= 1;
        Ok(items)
    }

    fn parse_object(&mut self) -> Result<Vec<(String, JsonValue)>> {
        self.depth += 1;
        if self.depth > self.max_depth {
            return Err(self.error("nesting too deep"));
        }
        self.advance(); // skip {
        self.skip_whitespace();

        if self.peek() == Some(b'}') {
            self.advance();
            self.depth -= 1;
            return Ok(Vec::new());
        }

        let mut items = Vec::new();
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            match self.peek() {
                Some(b':') => {
                    self.advance();
                }
                _ => return Err(self.error("expected ':'")),
            }
            self.skip_whitespace();
            let value = self.parse_value()?;
            items.push((key, value));
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => {
                    self.advance();
                }
                Some(b'}') => {
                    self.advance();
                    break;
                }
                _ => return Err(self.error("expected ',' or '}'")),
            }
        }
        self.depth -= 1;
        Ok(items)
    }
}
