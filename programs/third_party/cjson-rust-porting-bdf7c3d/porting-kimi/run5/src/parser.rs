use crate::{Error, Number, Value, NESTING_LIMIT};

/// Parse a JSON value from the input string.
///
/// If `require_null_terminated` is true, trailing non-whitespace data after
/// the value causes an error. Returns the parsed value and the byte offset
/// immediately after it.
pub fn parse(input: &str, require_null_terminated: bool) -> Result<(Value, usize), Error> {
    let bytes = input.as_bytes();
    let mut pos = skip_bom(bytes, 0);
    pos = skip_whitespace(bytes, pos);
    if pos >= bytes.len() {
        return Err(Error::UnexpectedEnd { position: pos });
    }
    let (value, mut end) = parse_value(bytes, pos, 0)?;
    end = skip_whitespace(bytes, end);
    if require_null_terminated && end < bytes.len() {
        return Err(Error::InvalidSyntax {
            position: end,
            message: "trailing data after JSON value",
        });
    }
    Ok((value, end))
}

fn skip_bom(bytes: &[u8], pos: usize) -> usize {
    if pos == 0 && bytes.len() >= 3 && bytes[0..3] == [0xEF, 0xBB, 0xBF] {
        3
    } else {
        pos
    }
}

fn skip_whitespace(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos] <= b' ' {
        pos += 1;
    }
    pos
}

fn parse_value(bytes: &[u8], pos: usize, depth: usize) -> Result<(Value, usize), Error> {
    if depth > NESTING_LIMIT {
        return Err(Error::TooDeeplyNested { position: pos });
    }
    if pos >= bytes.len() {
        return Err(Error::UnexpectedEnd { position: pos });
    }
    match bytes[pos] {
        b'n' => parse_null(bytes, pos),
        b'f' => parse_false(bytes, pos),
        b't' => parse_true(bytes, pos),
        b'"' => parse_string(bytes, pos),
        b'-' | b'0'..=b'9' => parse_number(bytes, pos),
        b'[' => parse_array(bytes, pos, depth),
        b'{' => parse_object(bytes, pos, depth),
        _ => Err(Error::InvalidSyntax {
            position: pos,
            message: "unexpected character",
        }),
    }
}

fn parse_null(bytes: &[u8], pos: usize) -> Result<(Value, usize), Error> {
    if pos + 4 <= bytes.len() && &bytes[pos..pos + 4] == b"null" {
        Ok((Value::Null, pos + 4))
    } else {
        Err(Error::InvalidSyntax {
            position: pos,
            message: "expected 'null'",
        })
    }
}

fn parse_false(bytes: &[u8], pos: usize) -> Result<(Value, usize), Error> {
    if pos + 5 <= bytes.len() && &bytes[pos..pos + 5] == b"false" {
        Ok((Value::Bool(false), pos + 5))
    } else {
        Err(Error::InvalidSyntax {
            position: pos,
            message: "expected 'false'",
        })
    }
}

fn parse_true(bytes: &[u8], pos: usize) -> Result<(Value, usize), Error> {
    if pos + 4 <= bytes.len() && &bytes[pos..pos + 4] == b"true" {
        Ok((Value::Bool(true), pos + 4))
    } else {
        Err(Error::InvalidSyntax {
            position: pos,
            message: "expected 'true'",
        })
    }
}

fn parse_string(bytes: &[u8], pos: usize) -> Result<(Value, usize), Error> {
    debug_assert_eq!(bytes[pos], b'"');
    let mut i = pos + 1;
    let mut start = i;
    let mut result = String::new();

    loop {
        if i >= bytes.len() {
            return Err(Error::UnexpectedEnd { position: i });
        }
        match bytes[i] {
            b'"' => {
                if start < i {
                    result.push_str(
                        std::str::from_utf8(&bytes[start..i]).map_err(|_| Error::InvalidSyntax {
                            position: start,
                            message: "invalid UTF-8",
                        })?,
                    );
                }
                return Ok((Value::String(result), i + 1));
            }
            b'\\' => {
                if start < i {
                    result.push_str(
                        std::str::from_utf8(&bytes[start..i]).map_err(|_| Error::InvalidSyntax {
                            position: start,
                            message: "invalid UTF-8",
                        })?,
                    );
                }
                if i + 1 >= bytes.len() {
                    return Err(Error::InvalidEscape { position: i });
                }
                match bytes[i + 1] {
                    b'"' => result.push('"'),
                    b'\\' => result.push('\\'),
                    b'/' => result.push('/'),
                    b'b' => result.push('\u{0008}'),
                    b'f' => result.push('\u{000C}'),
                    b'n' => result.push('\n'),
                    b'r' => result.push('\r'),
                    b't' => result.push('\t'),
                    b'u' => {
                        if i + 6 > bytes.len() {
                            return Err(Error::InvalidEscape { position: i });
                        }
                        let hex = parse_hex4(&bytes[i + 2..i + 6], i)?;
                        let mut codepoint = u32::from(hex);
                        let mut consumed = 6;
                        if (0xD800..=0xDBFF).contains(&codepoint) {
                            if i + 12 > bytes.len() || bytes[i + 6] != b'\\' || bytes[i + 7] != b'u'
                            {
                                return Err(Error::InvalidEscape { position: i });
                            }
                            let low = parse_hex4(&bytes[i + 8..i + 12], i)? as u32;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(Error::InvalidEscape { position: i });
                            }
                            codepoint = 0x10000 + (((codepoint & 0x3FF) << 10) | (low & 0x3FF));
                            consumed = 12;
                        }
                        if let Some(c) = char::from_u32(codepoint) {
                            result.push(c);
                        } else {
                            return Err(Error::InvalidEscape { position: i });
                        }
                        i += consumed;
                        start = i;
                        continue;
                    }
                    _ => return Err(Error::InvalidEscape { position: i }),
                }
                i += 2;
                start = i;
            }
            c if c < 0x20 => {
                return Err(Error::InvalidSyntax {
                    position: i,
                    message: "unescaped control character",
                });
            }
            _ => {
                i += 1;
            }
        }
    }
}

fn parse_hex4(bytes: &[u8], pos: usize) -> Result<u16, Error> {
    if bytes.len() < 4 {
        return Err(Error::InvalidEscape { position: pos });
    }
    let mut h: u16 = 0;
    for &b in bytes.iter().take(4) {
        h = (h << 4) | hex_digit(b, pos)?;
    }
    Ok(h)
}

fn hex_digit(b: u8, pos: usize) -> Result<u16, Error> {
    match b {
        b'0'..=b'9' => Ok(u16::from(b - b'0')),
        b'A'..=b'F' => Ok(u16::from(b - b'A' + 10)),
        b'a'..=b'f' => Ok(u16::from(b - b'a' + 10)),
        _ => Err(Error::InvalidEscape { position: pos }),
    }
}

fn parse_number(bytes: &[u8], pos: usize) -> Result<(Value, usize), Error> {
    let mut i = pos;

    if bytes[i] == b'-' {
        i += 1;
        if i >= bytes.len() {
            return Err(Error::InvalidNumber {
                position: pos,
                value: String::from_utf8_lossy(&bytes[pos..i]).to_string(),
            });
        }
    }

    if bytes[i] == b'0' {
        i += 1;
    } else if bytes[i].is_ascii_digit() {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    } else {
        return Err(Error::InvalidNumber {
            position: pos,
            value: String::from_utf8_lossy(&bytes[pos..i]).to_string(),
        });
    }

    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == frac_start {
            return Err(Error::InvalidNumber {
                position: pos,
                value: String::from_utf8_lossy(&bytes[pos..i]).to_string(),
            });
        }
    }

    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return Err(Error::InvalidNumber {
                position: pos,
                value: String::from_utf8_lossy(&bytes[pos..i]).to_string(),
            });
        }
    }

    let s = std::str::from_utf8(&bytes[pos..i])
        .map_err(|_| Error::InvalidSyntax {
            position: pos,
            message: "invalid UTF-8 in number",
        })?;
    let value: f64 = s
        .parse()
        .map_err(|_| Error::InvalidNumber {
            position: pos,
            value: s.to_string(),
        })?;

    Ok((Value::Number(Number::from_f64(value)), i))
}

fn parse_array(bytes: &[u8], pos: usize, depth: usize) -> Result<(Value, usize), Error> {
    debug_assert_eq!(bytes[pos], b'[');
    if depth >= NESTING_LIMIT {
        return Err(Error::TooDeeplyNested { position: pos });
    }
    let mut items = Vec::new();
    let mut i = pos + 1;
    i = skip_whitespace(bytes, i);
    if i < bytes.len() && bytes[i] == b']' {
        return Ok((Value::Array(items), i + 1));
    }

    loop {
        i = skip_whitespace(bytes, i);
        if i >= bytes.len() {
            return Err(Error::UnexpectedEnd { position: i });
        }
        let (value, next) = parse_value(bytes, i, depth + 1)?;
        items.push(value);
        i = skip_whitespace(bytes, next);
        if i >= bytes.len() {
            return Err(Error::UnexpectedEnd { position: i });
        }
        match bytes[i] {
            b',' => {
                i += 1;
            }
            b']' => {
                return Ok((Value::Array(items), i + 1));
            }
            _ => {
                return Err(Error::InvalidSyntax {
                    position: i,
                    message: "expected ',' or ']'",
                });
            }
        }
    }
}

fn parse_object(bytes: &[u8], pos: usize, depth: usize) -> Result<(Value, usize), Error> {
    debug_assert_eq!(bytes[pos], b'{');
    if depth >= NESTING_LIMIT {
        return Err(Error::TooDeeplyNested { position: pos });
    }
    let mut items = Vec::new();
    let mut i = pos + 1;
    i = skip_whitespace(bytes, i);
    if i < bytes.len() && bytes[i] == b'}' {
        return Ok((Value::Object(items), i + 1));
    }

    loop {
        i = skip_whitespace(bytes, i);
        if i >= bytes.len() || bytes[i] != b'"' {
            return Err(Error::InvalidSyntax {
                position: i,
                message: "expected string key",
            });
        }
        let (key_value, next) = parse_string(bytes, i)?;
        let key = match key_value {
            Value::String(s) => s,
            _ => unreachable!(),
        };
        i = skip_whitespace(bytes, next);
        if i >= bytes.len() || bytes[i] != b':' {
            return Err(Error::InvalidSyntax {
                position: i,
                message: "expected ':'",
            });
        }
        i += 1;
        i = skip_whitespace(bytes, i);
        let (value, next) = parse_value(bytes, i, depth + 1)?;
        items.push((key, value));
        i = skip_whitespace(bytes, next);
        if i >= bytes.len() {
            return Err(Error::UnexpectedEnd { position: i });
        }
        match bytes[i] {
            b',' => {
                i += 1;
            }
            b'}' => {
                return Ok((Value::Object(items), i + 1));
            }
            _ => {
                return Err(Error::InvalidSyntax {
                    position: i,
                    message: "expected ',' or '}'",
                });
            }
        }
    }
}
