//! JSON printer (serializer).

use crate::Value;

/// Render a [`Value`] to a formatted JSON string (like `cJSON_Print`).
#[must_use]
pub fn print(value: &Value) -> String {
    let mut output = String::new();
    print_value(value, &mut output, 0, true);
    output
}

/// Render a [`Value`] to a compact JSON string (like `cJSON_PrintUnformatted`).
#[must_use]
pub fn print_unformatted(value: &Value) -> String {
    let mut output = String::new();
    print_value(value, &mut output, 0, false);
    output
}

fn print_value(value: &Value, output: &mut String, depth: usize, format: bool) {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(true) => output.push_str("true"),
        Value::Bool(false) => output.push_str("false"),
        Value::Number(n) => output.push_str(&format_number(*n)),
        Value::String(s) => print_string(s, output),
        Value::Raw(s) => output.push_str(s),
        Value::Array(items) => print_array(items, output, depth, format),
        Value::Object(items) => print_object(items, output, depth, format),
    }
}

fn print_string(s: &str, output: &mut String) {
    output.push('"');
    for ch in s.chars() {
        match ch {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{0008}' => output.push_str("\\b"),
            '\u{000C}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                output.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => output.push(c),
        }
    }
    output.push('"');
}

fn print_array(items: &[Value], output: &mut String, depth: usize, format: bool) {
    output.push('[');
    for (i, item) in items.iter().enumerate() {
        print_value(item, output, depth + 1, format);
        if i + 1 < items.len() {
            output.push(',');
            if format {
                output.push(' ');
            }
        }
    }
    output.push(']');
}

fn print_object(items: &[(String, Value)], output: &mut String, depth: usize, format: bool) {
    output.push('{');
    if format {
        output.push('\n');
    }

    for (i, (key, value)) in items.iter().enumerate() {
        if format {
            for _ in 0..depth + 1 {
                output.push('\t');
            }
        }

        print_string(key, output);
        output.push(':');
        if format {
            output.push('\t');
        }
        print_value(value, output, depth + 1, format);

        if i + 1 < items.len() {
            output.push(',');
        }
        if format {
            output.push('\n');
        }
    }

    if format {
        for _ in 0..depth {
            output.push('\t');
        }
    }
    output.push('}');
}

fn format_number(n: f64) -> String {
    if n.is_nan() || n.is_infinite() {
        return "null".to_owned();
    }

    let int_val = n as i32;
    if n == (f64::from(int_val)) {
        return format!("{}", int_val);
    }

    format!("{}", n)
}

/// Minify a JSON string, removing whitespace and comments.
///
/// Unlike the C `cJSON_Minify`, this returns a new `String` because Rust
/// strings cannot be safely modified in place without `unsafe`.
#[must_use]
pub fn minify(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        let ch = bytes[i];
        match ch {
            b' ' | b'\t' | b'\r' | b'\n' => {
                i += 1;
            }
            b'/' if i + 1 < bytes.len() => match bytes[i + 1] {
                b'/' => {
                    i += 2;
                    while i < bytes.len() && bytes[i] != b'\n' {
                        i += 1;
                    }
                }
                b'*' => {
                    i += 2;
                    while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                        i += 1;
                    }
                    i += 2;
                }
                _ => {
                    output.push('/');
                    i += 1;
                }
            },
            b'"' => {
                output.push('"');
                i += 1;
                while i < bytes.len() {
                    let c = bytes[i];
                    output.push(c as char);
                    if c == b'\\' && i + 1 < bytes.len() {
                        i += 1;
                        output.push(bytes[i] as char);
                    } else if c == b'"' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
            }
            _ => {
                output.push(ch as char);
                i += 1;
            }
        }
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;

    #[test]
    fn print_simple_values() {
        assert_eq!(print(&Value::Null), "null");
        assert_eq!(print(&Value::Bool(true)), "true");
        assert_eq!(print(&Value::Bool(false)), "false");
        assert_eq!(print(&Value::Number(42.0)), "42");
        assert_eq!(print(&Value::String("hello".to_owned())), "\"hello\"");
    }

    #[test]
    fn print_escaped_string() {
        let s = Value::String("a\nb\tc\\d\"e".to_owned());
        assert_eq!(print(&s), "\"a\\nb\\tc\\\\d\\\"e\"");
    }

    #[test]
    fn print_array() {
        let arr = Value::array_from(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]);
        assert_eq!(print(&arr), "[1, 2, 3]");
        assert_eq!(print_unformatted(&arr), "[1,2,3]");
    }

    #[test]
    fn print_object() {
        let mut obj = Value::object();
        obj.add_string_to_object("name", "Alice");
        obj.add_number_to_object("age", 30.0);
        assert_eq!(
            print(&obj),
            "{\n\t\"name\":\t\"Alice\",\n\t\"age\":\t30\n}"
        );
    }

    #[test]
    fn print_nested() {
        let mut obj = Value::object();
        obj.add_item_to_object("items", Value::array_from(vec![Value::Number(1.0)]));
        assert_eq!(print(&obj), "{\n\t\"items\":\t[1]\n}");
    }

    #[test]
    fn number_formatting() {
        assert_eq!(format_number(f64::NAN), "null");
        assert_eq!(format_number(f64::INFINITY), "null");
        assert_eq!(format_number(1.0), "1");
        assert_eq!(format_number(-1.0), "-1");
        assert_eq!(format_number(1.5), "1.5");
    }

    #[test]
    fn minify_simple() {
        assert_eq!(minify("{ \"a\": 1 }"), "{\"a\":1}");
        assert_eq!(minify("[1, // comment\n 2]"), "[1,2]");
        assert_eq!(minify("[1, /* comment */ 2]"), "[1,2]");
    }
}
