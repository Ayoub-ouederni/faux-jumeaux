//! JSON printer/serializer module
//!
//! Converts Values back to JSON strings.

use crate::Value;

/// Serialize a Value to formatted (pretty-printed) JSON.
pub fn print_formatted(value: &Value) -> String {
    let mut output = String::new();
    print_value_formatted(value, &mut output, 0, true);
    output
}

/// Serialize a Value to compact JSON (no formatting).
pub fn print_compact(value: &Value) -> String {
    let mut output = String::new();
    print_value_compact(value, &mut output);
    output
}

/// Recursively print a value with formatting.
fn print_value_formatted(value: &Value, output: &mut String, depth: usize, _is_root: bool) {
    match value {
        Value::Null => {
            output.push_str("null");
        }
        Value::Boolean(true) => {
            output.push_str("true");
        }
        Value::Boolean(false) => {
            output.push_str("false");
        }
        Value::Number(n) => {
            if n.is_nan() || n.is_infinite() {
                // JSON doesn't support NaN or Infinity, output null
                output.push_str("null");
            } else if *n == n.trunc() && n.abs() < 1e15 {
                // Print as integer if it's a whole number
                output.push_str(&format!("{}", *n as i64));
            } else {
                // Use precision similar to cJSON
                let formatted = if n.abs() < 0.000001 || n.abs() >= 1e10 {
                    format!("{:.15e}", n)
                } else {
                    format!("{:.*}", 15, n)
                };
                output.push_str(formatted.trim_end_matches('0').trim_end_matches('.'));
            }
        }
        Value::String(s) => {
            print_string(s, output);
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                output.push_str("[]");
                return;
            }

            output.push('[');
            let indent = "    ".repeat(depth + 1);
            let outer_indent = "    ".repeat(depth);

            for (i, item) in arr.iter().enumerate() {
                output.push('\n');
                output.push_str(&indent);
                print_value_formatted(item, output, depth + 1, false);

                if i < arr.len() - 1 {
                    output.push(',');
                }
            }

            output.push('\n');
            output.push_str(&outer_indent);
            output.push(']');
        }
        Value::Object(map) => {
            if map.is_empty() {
                output.push_str("{}");
                return;
            }

            output.push('{');
            let indent = "    ".repeat(depth + 1);
            let outer_indent = "    ".repeat(depth);

            let keys: Vec<_> = map.keys().collect();

            for (i, key) in keys.iter().enumerate() {
                output.push('\n');
                output.push_str(&indent);
                print_string(key, output);
                output.push_str(": ");
                if let Some(value) = map.get(key.as_str()) {
                    print_value_formatted(value, output, depth + 1, false);
                }

                if i < keys.len() - 1 {
                    output.push(',');
                }
            }

            output.push('\n');
            output.push_str(&outer_indent);
            output.push('}');
        }
    }
}

/// Recursively print a value without formatting.
fn print_value_compact(value: &Value, output: &mut String) {
    match value {
        Value::Null => {
            output.push_str("null");
        }
        Value::Boolean(true) => {
            output.push_str("true");
        }
        Value::Boolean(false) => {
            output.push_str("false");
        }
        Value::Number(n) => {
            if n.is_nan() || n.is_infinite() {
                output.push_str("null");
            } else if *n == n.trunc() && n.abs() < 1e15 {
                output.push_str(&format!("{}", *n as i64));
            } else {
                let formatted = if n.abs() < 0.000001 || n.abs() >= 1e10 {
                    format!("{:.15e}", n)
                } else {
                    format!("{:.*}", 15, n)
                };
                output.push_str(formatted.trim_end_matches('0').trim_end_matches('.'));
            }
        }
        Value::String(s) => {
            print_string(s, output);
        }
        Value::Array(arr) => {
            output.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    output.push(',');
                }
                print_value_compact(item, output);
            }
            output.push(']');
        }
        Value::Object(map) => {
            output.push('{');
            let keys: Vec<_> = map.keys().collect();
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    output.push(',');
                }
                print_string(key, output);
                output.push(':');
                if let Some(value) = map.get(key.as_str()) {
                    print_value_compact(value, output);
                }
            }
            output.push('}');
        }
    }
}

/// Print a string with proper escaping.
fn print_string(s: &str, output: &mut String) {
    output.push('"');

    for c in s.chars() {
        match c {
            '\x08' => output.push_str("\\b"),
            '\u{000C}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\x00'..='\x1f' => {
                output.push_str(&format!("\\u{:04x}", c as u32));
            }
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '/' => output.push('/'),
            _ if c < '\u{80}' => output.push(c),
            _ => {
                // For non-ASCII characters, output as-is (UTF-8)
                output.push(c);
            }
        }
    }

    output.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Value;
    use std::collections::HashMap;

    #[test]
    fn test_print_null() {
        let v = Value::Null;
        assert_eq!(print_compact(&v), "null");
        assert_eq!(print_formatted(&v), "null");
    }

    #[test]
    fn test_print_bool() {
        let v = Value::Boolean(true);
        assert_eq!(print_compact(&v), "true");
        assert_eq!(print_formatted(&v), "true");

        let v = Value::Boolean(false);
        assert_eq!(print_compact(&v), "false");
        assert_eq!(print_formatted(&v), "false");
    }

    #[test]
    fn test_print_number() {
        let v = Value::Number(42.0);
        assert_eq!(print_compact(&v), "42");
        assert_eq!(print_formatted(&v), "42");

        let v = Value::Number(3.14);
        assert!(print_compact(&v).starts_with("3.14"));
    }

    #[test]
    fn test_print_nan() {
        let v = Value::Number(f64::NAN);
        assert_eq!(print_compact(&v), "null");
    }

    #[test]
    fn test_print_inf() {
        let v = Value::Number(f64::INFINITY);
        assert_eq!(print_compact(&v), "null");
    }

    #[test]
    fn test_print_string() {
        let v = Value::String("hello".to_string());
        assert_eq!(print_compact(&v), r#""hello""#);
        assert_eq!(print_formatted(&v), r#""hello""#);
    }

    #[test]
    fn test_print_string_escape() {
        let v = Value::String("hello\nworld".to_string());
        assert_eq!(print_compact(&v), r#""hello\nworld""#);
    }

    #[test]
    fn test_print_string_quote() {
        let v = Value::String("say \"hello\"".to_string());
        assert_eq!(print_compact(&v), r#""say \"hello\"""#);
    }

    #[test]
    fn test_print_string_backslash() {
        let v = Value::String("path\\to\\file".to_string());
        assert_eq!(print_compact(&v), r#""path\\to\\file""#);
    }

    #[test]
    fn test_print_empty_array() {
        let v = Value::Array(vec![]);
        assert_eq!(print_compact(&v), "[]");
        assert_eq!(print_formatted(&v), "[]");
    }

    #[test]
    fn test_print_simple_array() {
        let v = Value::Array(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]);
        assert_eq!(print_compact(&v), "[1,2,3]");

        // Formatted version should have newlines
        let formatted = print_formatted(&v);
        assert!(formatted.contains('\n'));
        assert!(formatted.contains("1"));
        assert!(formatted.contains("2"));
        assert!(formatted.contains("3"));
    }

    #[test]
    fn test_print_empty_object() {
        let v = Value::Object(HashMap::new());
        assert_eq!(print_compact(&v), "{}");
        assert_eq!(print_formatted(&v), "{}");
    }

    #[test]
    fn test_print_simple_object() {
        let mut map = HashMap::new();
        map.insert("name".to_string(), Value::String("Alice".to_string()));
        let v = Value::Object(map);

        let compact = print_compact(&v);
        assert!(compact.contains(r#""name":"Alice""#));

        let formatted = print_formatted(&v);
        assert!(formatted.contains('\n'));
        assert!(formatted.contains("name"));
        assert!(formatted.contains("Alice"));
    }

    #[test]
    fn test_print_nested() {
        let nested = Value::Object({
            let mut map = HashMap::new();
            map.insert("value".to_string(), Value::Number(42.0));
            map
        });
        let arr = Value::Array(vec![nested]);

        let compact = print_compact(&arr);
        assert!(compact.contains("value"));
        assert!(compact.contains("42"));
    }
}
