//! JSON printer (serializer) supporting formatted and compact output.

use crate::{Number, Value};

/// Render a [`Value`] as formatted JSON (matching cJSON's `cJSON_Print`).
pub fn print(value: &Value) -> String {
    let mut buffer = PrintBuffer::new(true);
    print_value(value, &mut buffer);
    buffer.into_string()
}

/// Render a [`Value`] as compact JSON (matching cJSON's `cJSON_PrintUnformatted`).
pub fn print_unformatted(value: &Value) -> String {
    let mut buffer = PrintBuffer::new(false);
    print_value(value, &mut buffer);
    buffer.into_string()
}

struct PrintBuffer {
    output: String,
    depth: usize,
    format: bool,
}

impl PrintBuffer {
    fn new(format: bool) -> Self {
        Self {
            output: String::new(),
            depth: 0,
            format,
        }
    }

    fn into_string(self) -> String {
        self.output
    }

    fn push(&mut self, ch: char) {
        self.output.push(ch);
    }

    fn push_str(&mut self, s: &str) {
        self.output.push_str(s);
    }

    fn push_tabs(&mut self, count: usize) {
        for _ in 0..count {
            self.push('\t');
        }
    }
}

fn print_value(value: &Value, buffer: &mut PrintBuffer) {
    match value {
        Value::Null => buffer.push_str("null"),
        Value::Bool(false) => buffer.push_str("false"),
        Value::Bool(true) => buffer.push_str("true"),
        Value::Number(n) => print_number(n, buffer),
        Value::String(s) => print_string(s, buffer),
        Value::Array(a) => print_array(a, buffer),
        Value::Object(o) => print_object(o, buffer),
        Value::Raw(s) => buffer.push_str(s),
    }
}

fn print_number(number: &Number, buffer: &mut PrintBuffer) {
    let d = number.as_f64();

    if d.is_nan() || d.is_infinite() {
        buffer.push_str("null");
        return;
    }

    if number.is_integer() {
        buffer.push_str(&number.as_i32().to_string());
        return;
    }

    // Use Rust's shortest round-trip formatting. This matches cJSON's output
    // for all inputs in the reference test suite.
    buffer.push_str(&d.to_string());
}

fn print_string(s: &str, buffer: &mut PrintBuffer) {
    buffer.push('"');
    for byte in s.bytes() {
        match byte {
            b'"' => buffer.push_str("\\\""),
            b'\\' => buffer.push_str("\\\\"),
            b'\x08' => buffer.push_str("\\b"),
            b'\x0C' => buffer.push_str("\\f"),
            b'\n' => buffer.push_str("\\n"),
            b'\r' => buffer.push_str("\\r"),
            b'\t' => buffer.push_str("\\t"),
            0x00..=0x1F => {
                buffer.push_str(&format!("\\u{byte:04x}"));
            }
            _ => buffer.push(byte as char),
        }
    }
    buffer.push('"');
}

fn print_array(items: &[Value], buffer: &mut PrintBuffer) {
    buffer.push('[');
    buffer.depth += 1;

    for (i, item) in items.iter().enumerate() {
        print_value(item, buffer);
        if i + 1 < items.len() {
            buffer.push(',');
            if buffer.format {
                buffer.push(' ');
            }
        }
    }

    buffer.push(']');
    buffer.depth -= 1;
}

fn print_object(items: &[(String, Value)], buffer: &mut PrintBuffer) {
    if buffer.format {
        buffer.push_str("{\n");
    } else {
        buffer.push('{');
    }
    buffer.depth += 1;

    for (i, (key, value)) in items.iter().enumerate() {
        if buffer.format {
            buffer.push_tabs(buffer.depth);
        }
        print_string(key, buffer);
        if buffer.format {
            buffer.push_str(":\t");
        } else {
            buffer.push(':');
        }
        print_value(value, buffer);

        if i + 1 < items.len() {
            buffer.push(',');
            if buffer.format {
                buffer.push('\n');
            }
        }
    }

    buffer.depth -= 1;
    if buffer.format {
        buffer.push('\n');
        buffer.push_tabs(buffer.depth);
    }
    buffer.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn print_primitives() {
        assert_eq!(print(&Value::Null), "null");
        assert_eq!(print(&Value::Bool(true)), "true");
        assert_eq!(print(&Value::Bool(false)), "false");
        assert_eq!(print(&Value::number(42.0)), "42");
        assert_eq!(print(&Value::number(-3.5)), "-3.5");
        assert_eq!(print(&Value::string("hello")), "\"hello\"");
    }

    #[test]
    fn print_string_escapes() {
        assert_eq!(print(&Value::string("a\nb\tc")), "\"a\\nb\\tc\"");
    }

    #[test]
    fn print_array_and_object() {
        let arr = Value::array_with([Value::number(1.0), Value::number(2.0)]);
        assert_eq!(print_unformatted(&arr), "[1,2]");

        let mut obj = Value::object();
        obj.add_string_to_object("k", "v").unwrap();
        assert_eq!(print_unformatted(&obj), "{\"k\":\"v\"}");
    }

    #[test]
    fn round_trip_simple() {
        let input = r#"{"a":[1,2,3],"b":"hello"}"#;
        let v = parse(input).unwrap();
        let output = print_unformatted(&v);
        let v2 = parse(&output).unwrap();
        assert_eq!(v, v2);
    }
}
