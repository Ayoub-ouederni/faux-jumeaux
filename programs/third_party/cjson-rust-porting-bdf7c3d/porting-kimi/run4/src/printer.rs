//! JSON printer / serializer, matching cJSON's formatted and compact output.

use crate::{Number, Value};
use std::f64;

/// Serialize a value to formatted JSON.
pub fn print(value: &Value) -> String {
    let mut ctx = PrintContext::new(true);
    ctx.print_value(value);
    ctx.buffer
}

/// Serialize a value to compact JSON.
pub fn print_unformatted(value: &Value) -> String {
    let mut ctx = PrintContext::new(false);
    ctx.print_value(value);
    ctx.buffer
}

struct PrintContext {
    buffer: String,
    format: bool,
    depth: usize,
}

impl PrintContext {
    fn new(format: bool) -> Self {
        Self {
            buffer: String::new(),
            format,
            depth: 0,
        }
    }

    fn push(&mut self, ch: char) {
        self.buffer.push(ch);
    }

    fn push_str(&mut self, s: &str) {
        self.buffer.push_str(s);
    }

    fn print_tabs(&mut self, count: usize) {
        for _ in 0..count {
            self.push('\t');
        }
    }

    fn print_value(&mut self, value: &Value) {
        match value {
            Value::Null => self.push_str("null"),
            Value::Bool(true) => self.push_str("true"),
            Value::Bool(false) => self.push_str("false"),
            Value::Number(n) => self.print_number(*n),
            Value::String(s) => self.print_string(s),
            Value::Array(a) => self.print_array(a),
            Value::Object(o) => self.print_object(o),
            Value::Raw(s) => self.push_str(s),
        }
    }

    fn print_number(&mut self, number: Number) {
        let d = number.as_f64();
        if d.is_nan() || d.is_infinite() {
            self.push_str("null");
            return;
        }

        if d == f64::from(number.as_i32()) {
            self.push_str(&number.as_i32().to_string());
            return;
        }

        self.push_str(&format!("{}", d));
    }

    fn print_string(&mut self, s: &str) {
        self.push('"');
        for ch in s.chars() {
            match ch {
                '"' => self.push_str("\\\""),
                '\\' => self.push_str("\\\\"),
                '\u{0008}' => self.push_str("\\b"),
                '\u{000C}' => self.push_str("\\f"),
                '\n' => self.push_str("\\n"),
                '\r' => self.push_str("\\r"),
                '\t' => self.push_str("\\t"),
                c if (c as u32) < 0x20 => {
                    self.push_str(&format!("\\u{:04x}", c as u32));
                }
                c => self.push(c),
            }
        }
        self.push('"');
    }

    fn print_array(&mut self, array: &[Value]) {
        self.push('[');
        self.depth += 1;

        for (i, item) in array.iter().enumerate() {
            self.print_value(item);
            if i + 1 < array.len() {
                self.push(',');
                if self.format {
                    self.push(' ');
                }
            }
        }

        self.push(']');
        self.depth -= 1;
    }

    fn print_object(&mut self, object: &[(String, Value)]) {
        self.push('{');
        if self.format {
            self.push('\n');
        }
        self.depth += 1;

        for (i, (key, value)) in object.iter().enumerate() {
            if self.format {
                self.print_tabs(self.depth);
            }
            self.print_string(key);
            self.push(':');
            if self.format {
                self.push('\t');
            }
            self.print_value(value);

            if i + 1 < object.len() {
                self.push(',');
            }
            if self.format {
                self.push('\n');
            }
        }

        if self.format {
            self.print_tabs(self.depth.saturating_sub(1));
        }
        self.push('}');
        self.depth -= 1;
    }
}

/// Minify a JSON string, removing whitespace and comments.
///
/// Matches cJSON's `cJSON_Minify` behavior.
pub fn minify(json: &str) -> String {
    let mut output = String::with_capacity(json.len());
    let mut chars = json.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' | '\r' | '\n' => {}
            '/' => match chars.peek() {
                Some('/') => {
                    // Skip until newline.
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                }
                Some('*') => {
                    chars.next(); // consume '*'
                    let mut prev = '\0';
                    for c in chars.by_ref() {
                        if prev == '*' && c == '/' {
                            break;
                        }
                        prev = c;
                    }
                }
                _ => output.push('/'),
            },
            '"' => {
                output.push('"');
                let mut prev = '\0';
                for c in chars.by_ref() {
                    output.push(c);
                    if c == '"' && prev != '\\' {
                        break;
                    }
                    // Handle escaped quote within escape sequence.
                    if prev == '\\' {
                        prev = '\0';
                    } else {
                        prev = c;
                    }
                }
            }
            _ => output.push(ch),
        }
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;

    #[test]
    fn print_primitives() {
        assert_eq!(print(&Value::Null), "null");
        assert_eq!(print(&Value::Bool(true)), "true");
        assert_eq!(print(&Value::Bool(false)), "false");
        assert_eq!(print(&Value::Number(Number::new(42.0))), "42");
        assert_eq!(print(&Value::string("hello")), "\"hello\"");
    }

    #[test]
    fn print_escaped_string() {
        assert_eq!(
            print(&Value::string("hello\nworld")),
            "\"hello\\nworld\""
        );
        assert_eq!(print(&Value::string("\u{0001}")), "\"\\u0001\"");
    }

    #[test]
    fn print_numbers() {
        assert_eq!(print(&Value::Number(Number::new(1.5))), "1.5");
        assert_eq!(print(&Value::Number(Number::new(1e20))), "100000000000000000000");
        assert_eq!(print(&Value::Number(Number::new(f64::NAN))), "null");
    }

    #[test]
    fn print_array() {
        let v = Value::array_with([Value::number(1.0), Value::string("two")]);
        assert_eq!(print(&v), "[1, \"two\"]");
        assert_eq!(print_unformatted(&v), "[1,\"two\"]");
    }

    #[test]
    fn print_object() {
        let mut v = Value::object();
        v.add_item_to_object("k", Value::number(1.0));
        assert_eq!(print_unformatted(&v), "{\"k\":1}");
    }

    #[test]
    fn minify_basic() {
        assert_eq!(minify(" { \"a\" : 1 } "), "{\"a\":1}");
        assert_eq!(minify(" // comment\n{\"a\":1}"), "{\"a\":1}");
        assert_eq!(minify(" /* comment */ {\"a\":1}"), "{\"a\":1}");
        assert_eq!(minify(r#"{\"a\":\"b // c\"}"#), r#"{\"a\":\"b // c\"}"#);
    }
}
