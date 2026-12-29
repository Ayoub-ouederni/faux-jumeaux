use crate::{make_error, CJson, CJsonEntry, Error, ErrorKind, ParseOptions, ParseOutput};

pub(crate) fn parse_bytes_with_options(
    input: &[u8],
    options: ParseOptions,
) -> Result<ParseOutput, Error> {
    let mut parser = Parser::new(input, options);
    parser.parse()
}

struct Parser<'a> {
    input: &'a [u8],
    index: usize,
    options: ParseOptions,
}

impl<'a> Parser<'a> {
    fn new(input: &'a [u8], options: ParseOptions) -> Self {
        Self {
            input,
            index: 0,
            options,
        }
    }

    fn parse(&mut self) -> Result<ParseOutput, Error> {
        if self.input.is_empty() {
            return Err(self.error(ErrorKind::EmptyInput));
        }

        self.skip_bom();
        self.skip_whitespace();
        if self.index >= self.input.len() {
            return Err(self.error(ErrorKind::EmptyInput));
        }

        let value = self.parse_value(0)?;
        let parse_end = self.index;

        if self.options.require_null_terminated {
            self.skip_whitespace();
            if self.index < self.input.len() && self.input[self.index] != 0 {
                return Err(self.error(ErrorKind::TrailingCharacters));
            }
        }

        Ok(ParseOutput { value, parse_end })
    }

    fn parse_value(&mut self, depth: usize) -> Result<CJson, Error> {
        let Some(&byte) = self.input.get(self.index) else {
            return Err(self.error(ErrorKind::UnexpectedEnd));
        };

        match byte {
            b'n' => self.expect_keyword(b"null", CJson::Null),
            b'f' => self.expect_keyword(b"false", CJson::Bool(false)),
            b't' => self.expect_keyword(b"true", CJson::Bool(true)),
            b'"' => self.parse_string().map(CJson::String),
            b'-' | b'0'..=b'9' => self.parse_number().map(CJson::Number),
            b'[' => self.parse_array(depth + 1),
            b'{' => self.parse_object(depth + 1),
            _ => Err(self.error(ErrorKind::UnexpectedToken(byte))),
        }
    }

    fn parse_array(&mut self, depth: usize) -> Result<CJson, Error> {
        if depth > self.options.nesting_limit {
            return Err(self.error(ErrorKind::NestingLimitExceeded));
        }

        self.index += 1;
        self.skip_whitespace();

        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.index += 1;
            return Ok(CJson::Array(items));
        }

        loop {
            items.push(self.parse_value(depth)?);
            self.skip_whitespace();

            match self.peek() {
                Some(b',') => {
                    self.index += 1;
                    self.skip_whitespace();
                }
                Some(b']') => {
                    self.index += 1;
                    break;
                }
                Some(byte) => return Err(self.error(ErrorKind::UnexpectedToken(byte))),
                None => return Err(self.error(ErrorKind::UnexpectedEnd)),
            }
        }

        Ok(CJson::Array(items))
    }

    fn parse_object(&mut self, depth: usize) -> Result<CJson, Error> {
        if depth > self.options.nesting_limit {
            return Err(self.error(ErrorKind::NestingLimitExceeded));
        }

        self.index += 1;
        self.skip_whitespace();

        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.index += 1;
            return Ok(CJson::Object(entries));
        }

        loop {
            let key = self.parse_string()?;
            self.skip_whitespace();

            match self.peek() {
                Some(b':') => self.index += 1,
                Some(byte) => return Err(self.error(ErrorKind::UnexpectedToken(byte))),
                None => return Err(self.error(ErrorKind::UnexpectedEnd)),
            }

            self.skip_whitespace();
            let value = self.parse_value(depth)?;
            entries.push(CJsonEntry::new(key, value));
            self.skip_whitespace();

            match self.peek() {
                Some(b',') => {
                    self.index += 1;
                    self.skip_whitespace();
                }
                Some(b'}') => {
                    self.index += 1;
                    break;
                }
                Some(byte) => return Err(self.error(ErrorKind::UnexpectedToken(byte))),
                None => return Err(self.error(ErrorKind::UnexpectedEnd)),
            }
        }

        Ok(CJson::Object(entries))
    }

    fn parse_number(&mut self) -> Result<f64, Error> {
        let start = self.index;
        while let Some(byte) = self.peek() {
            match byte {
                b'0'..=b'9' | b'+' | b'-' | b'e' | b'E' | b'.' => self.index += 1,
                _ => break,
            }
        }

        let end = self.index;
        let raw = std::str::from_utf8(&self.input[start..end]).map_err(|_| {
            self.index = start;
            self.error(ErrorKind::InvalidUtf8)
        })?;

        for prefix_len in (1..=raw.len()).rev() {
            let candidate = &raw[..prefix_len];
            if let Ok(number) = candidate.parse::<f64>() {
                self.index = start + prefix_len;
                return Ok(number);
            }
        }

        self.index = start;
        Err(self.error(ErrorKind::InvalidNumber))
    }

    fn parse_string(&mut self) -> Result<String, Error> {
        if self.peek() != Some(b'"') {
            return Err(self.error(ErrorKind::UnexpectedToken(self.peek().unwrap_or_default())));
        }

        self.index += 1;
        let mut output = String::new();

        loop {
            let chunk_start = self.index;
            while let Some(byte) = self.peek() {
                if byte == b'"' || byte == b'\\' {
                    break;
                }
                self.index += 1;
            }

            if chunk_start < self.index {
                let chunk = std::str::from_utf8(&self.input[chunk_start..self.index])
                    .map_err(|_| make_error(self.input, chunk_start, ErrorKind::InvalidUtf8))?;
                output.push_str(chunk);
            }

            let Some(byte) = self.peek() else {
                return Err(self.error(ErrorKind::UnexpectedEnd));
            };

            match byte {
                b'"' => {
                    self.index += 1;
                    return Ok(output);
                }
                b'\\' => {
                    self.index += 1;
                    let Some(escape) = self.peek() else {
                        return Err(self.error(ErrorKind::UnexpectedEnd));
                    };
                    self.index += 1;
                    match escape {
                        b'b' => output.push('\u{0008}'),
                        b'f' => output.push('\u{000c}'),
                        b'n' => output.push('\n'),
                        b'r' => output.push('\r'),
                        b't' => output.push('\t'),
                        b'"' => output.push('"'),
                        b'\\' => output.push('\\'),
                        b'/' => output.push('/'),
                        b'u' => output.push(self.parse_unicode_escape()?),
                        other => return Err(self.error(ErrorKind::InvalidEscape(other))),
                    }
                }
                other => return Err(self.error(ErrorKind::UnexpectedToken(other))),
            }
        }
    }

    fn parse_unicode_escape(&mut self) -> Result<char, Error> {
        let first = self.parse_hex4(self.index)?;
        self.index += 4;

        let codepoint = if (0xD800..=0xDBFF).contains(&first) {
            if self.peek() != Some(b'\\') || self.input.get(self.index + 1) != Some(&b'u') {
                return Err(self.error(ErrorKind::InvalidUnicodeEscape));
            }
            self.index += 2;
            let second = self.parse_hex4(self.index)?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err(self.error(ErrorKind::InvalidUnicodeEscape));
            }
            self.index += 4;
            0x10000 + (((first - 0xD800) as u32) << 10) + ((second - 0xDC00) as u32)
        } else if (0xDC00..=0xDFFF).contains(&first) {
            return Err(self.error(ErrorKind::InvalidUnicodeEscape));
        } else {
            first as u32
        };

        char::from_u32(codepoint).ok_or_else(|| self.error(ErrorKind::InvalidUnicodeEscape))
    }

    fn parse_hex4(&self, offset: usize) -> Result<u16, Error> {
        let bytes = self
            .input
            .get(offset..offset + 4)
            .ok_or_else(|| make_error(self.input, offset, ErrorKind::UnexpectedEnd))?;

        let mut value = 0u16;
        for &byte in bytes {
            value <<= 4;
            value |= match byte {
                b'0'..=b'9' => (byte - b'0') as u16,
                b'a'..=b'f' => (byte - b'a' + 10) as u16,
                b'A'..=b'F' => (byte - b'A' + 10) as u16,
                _ => return Err(make_error(self.input, offset, ErrorKind::InvalidUnicodeEscape)),
            };
        }

        Ok(value)
    }

    fn expect_keyword(&mut self, keyword: &[u8], value: CJson) -> Result<CJson, Error> {
        let end = self.index + keyword.len();
        if self.input.get(self.index..end) == Some(keyword) {
            self.index = end;
            Ok(value)
        } else if let Some(byte) = self.peek() {
            Err(self.error(ErrorKind::UnexpectedToken(byte)))
        } else {
            Err(self.error(ErrorKind::UnexpectedEnd))
        }
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(byte) if byte <= 32) {
            self.index += 1;
        }
    }

    fn skip_bom(&mut self) {
        if self.input.starts_with(&[0xEF, 0xBB, 0xBF]) {
            self.index = 3;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.index).copied()
    }

    fn error(&self, kind: ErrorKind) -> Error {
        make_error(self.input, self.index, kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ParseOptions;

    #[test]
    fn parses_utf16_surrogate_pair() {
        let output = parse_bytes_with_options(br#""\uD83D\udc31""#, ParseOptions::default())
            .expect("surrogate pair should parse");
        assert_eq!(output.value, CJson::String("🐱".to_owned()));
    }

    #[test]
    fn parse_with_opts_returns_parse_end_before_trailing_text() {
        let output = parse_bytes_with_options(b"[] trailing", ParseOptions::default())
            .expect("array should parse");
        assert_eq!(output.parse_end, 2);
    }
}
