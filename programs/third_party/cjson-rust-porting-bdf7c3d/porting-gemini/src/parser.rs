use crate::value::JsonValue;
use crate::error::Error;
use std::iter::Peekable;
use std::str::Chars;

pub fn parse(input: &str) -> Result<JsonValue, Error> {
    let mut parser = Parser::new(input);
    let value = parser.parse_value()?;
    parser.skip_whitespace();
    if parser.chars.peek().is_some() {
        return Err(Error::InvalidJsonWithContext("Extra data after JSON".to_string()));
    }
    Ok(value)
}

struct Parser<'a> {
    chars: Peekable<Chars<'a>>,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Parser {
            chars: input.chars().peekable(),
        }
    }

    fn skip_whitespace(&mut self) {
        while let Some(&c) = self.chars.peek() {
            if c.is_whitespace() {
                self.chars.next();
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, Error> {
        self.skip_whitespace();
        match self.chars.peek() {
            Some(&c) => match c {
                'n' => self.parse_null(),
                't' => self.parse_true(),
                'f' => self.parse_false(),
                '"' => self.parse_string(),
                '[' => self.parse_array(),
                '{' => self.parse_object(),
                '-' | '0'..='9' => self.parse_number(),
                _ => Err(Error::InvalidJsonWithContext(format!("Unexpected character: {}", c))),
            },
            None => Err(Error::UnexpectedEnd),
        }
    }

    fn parse_null(&mut self) -> Result<JsonValue, Error> {
        self.consume("null").map(|_| JsonValue::Null)
    }

    fn parse_true(&mut self) -> Result<JsonValue, Error> {
        self.consume("true").map(|_| JsonValue::Bool(true))
    }

    fn parse_false(&mut self) -> Result<JsonValue, Error> {
        self.consume("false").map(|_| JsonValue::Bool(false))
    }

    fn consume(&mut self, expected: &str) -> Result<(), Error> {
        for c in expected.chars() {
            if self.chars.next() != Some(c) {
                return Err(Error::InvalidJsonWithContext(format!("Expected '{}'", expected)));
            }
        }
        Ok(())
    }

    fn parse_number(&mut self) -> Result<JsonValue, Error> {
        let mut num_str = String::new();

        // Handle negative sign
        if let Some(&c) = self.chars.peek()
            && c == '-' {
                num_str.push(self.chars.next().unwrap());
            }

        // Integer part
        let mut has_digits = false;
        while let Some(&c) = self.chars.peek() {
            if c.is_ascii_digit() {
                num_str.push(self.chars.next().unwrap());
                has_digits = true;
            } else {
                break;
            }
        }

        if !has_digits {
             return Err(Error::InvalidNumber);
        }

        // Fraction part
        if let Some(&c) = self.chars.peek()
            && c == '.' {
                num_str.push(self.chars.next().unwrap());
                let mut has_frac_digits = false;
                while let Some(&next_c) = self.chars.peek() {
                    if next_c.is_ascii_digit() {
                        num_str.push(self.chars.next().unwrap());
                        has_frac_digits = true;
                    } else {
                        break;
                    }
                }
                if !has_frac_digits {
                    return Err(Error::InvalidNumber);
                }
            }

        // Exponent part
        if let Some(&c) = self.chars.peek()
            && (c == 'e' || c == 'E') {
                num_str.push(self.chars.next().unwrap());
                if let Some(&next_c) = self.chars.peek()
                    && (next_c == '+' || next_c == '-') {
                        num_str.push(self.chars.next().unwrap());
                    }
                let mut has_exp_digits = false;
                while let Some(&next_c) = self.chars.peek() {
                    if next_c.is_ascii_digit() {
                        num_str.push(self.chars.next().unwrap());
                        has_exp_digits = true;
                    } else {
                        break;
                    }
                }
                if !has_exp_digits {
                    return Err(Error::InvalidNumber);
                }
            }

        num_str.parse::<f64>()
            .map(JsonValue::Number)
            .map_err(|_| Error::InvalidNumber)
    }

    fn parse_string(&mut self) -> Result<JsonValue, Error> {
        if self.chars.next() != Some('"') {
            return Err(Error::InvalidString);
        }

        let mut s = String::new();
        while let Some(c) = self.chars.next() {
            if c == '"' {
                return Ok(JsonValue::String(s));
            }
            if c == '\\' {
                match self.chars.next() {
                    Some('"') => s.push('"'),
                    Some('\\') => s.push('\\'),
                    Some('/') => s.push('/'),
                    Some('b') => s.push('\x08'),
                    Some('f') => s.push('\x0c'),
                    Some('n') => s.push('\n'),
                    Some('r') => s.push('\r'),
                    Some('t') => s.push('\t'),
                    Some('u') => {
                        let u1 = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&u1) {
                            // High surrogate, expect low surrogate
                            if self.chars.next() != Some('\\') || self.chars.next() != Some('u') {
                                return Err(Error::InvalidString);
                            }
                            let u2 = self.parse_hex4()?;
                             if (0xDC00..=0xDFFF).contains(&u2) {
                                let c = 0x10000 + (((u1 - 0xD800) as u32) << 10) + ((u2 - 0xDC00) as u32);
                                if let Some(ch) = std::char::from_u32(c) {
                                    s.push(ch);
                                } else {
                                    return Err(Error::InvalidString);
                                }
                             } else {
                                 return Err(Error::InvalidString);
                             }
                        } else if let Some(ch) = std::char::from_u32(u1 as u32) {
                            s.push(ch);
                        } else {
                            return Err(Error::InvalidString);
                        }
                    }
                    _ => return Err(Error::InvalidString),
                }
            } else {
                s.push(c);
            }
        }
        Err(Error::UnexpectedEnd)
    }

    fn parse_hex4(&mut self) -> Result<u16, Error> {
        let mut val = 0;
        for _ in 0..4 {
            let c = self.chars.next().ok_or(Error::UnexpectedEnd)?;
            if let Some(d) = c.to_digit(16) {
                val = val * 16 + d;
            } else {
                return Err(Error::InvalidString);
            }
        }
        Ok(val as u16)
    }

    fn parse_array(&mut self) -> Result<JsonValue, Error> {
        if self.chars.next() != Some('[') {
            return Err(Error::InvalidArray);
        }
        self.skip_whitespace();
        if let Some(&c) = self.chars.peek()
            && c == ']' {
                self.chars.next();
                return Ok(JsonValue::Array(Vec::new()));
            }

        let mut arr = Vec::new();
        loop {
            arr.push(self.parse_value()?);
            self.skip_whitespace();
            match self.chars.peek() {
                Some(',') => {
                    self.chars.next();
                },
                Some(']') => {
                    self.chars.next();
                    break;
                },
                _ => return Err(Error::InvalidArray),
            }
        }
        Ok(JsonValue::Array(arr))
    }

    fn parse_object(&mut self) -> Result<JsonValue, Error> {
        if self.chars.next() != Some('{') {
            return Err(Error::InvalidObject);
        }
        self.skip_whitespace();
        if let Some(&c) = self.chars.peek()
            && c == '}' {
                self.chars.next();
                return Ok(JsonValue::Object(Vec::new()));
            }

        let mut obj = Vec::new();
        loop {
            self.skip_whitespace();
            // Key must be a string
            let key = if let Some('"') = self.chars.peek() {
                 if let JsonValue::String(s) = self.parse_string()? {
                     s
                 } else {
                     return Err(Error::InvalidObject);
                 }
            } else {
                return Err(Error::InvalidObject);
            };

            self.skip_whitespace();
            if self.chars.next() != Some(':') {
                return Err(Error::InvalidObject);
            }
            let value = self.parse_value()?;
            obj.push((key, value));
            self.skip_whitespace();
            match self.chars.peek() {
                Some(',') => {
                     self.chars.next();
                },
                Some('}') => {
                    self.chars.next();
                    break;
                },
                _ => return Err(Error::InvalidObject),
            }
        }
        Ok(JsonValue::Object(obj))
    }
}
