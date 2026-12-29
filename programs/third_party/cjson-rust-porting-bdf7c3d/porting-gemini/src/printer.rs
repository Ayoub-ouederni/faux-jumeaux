use crate::value::JsonValue;

pub fn print(value: &JsonValue) -> String {
    let mut out = String::new();
    print_recursive(value, &mut out, 0, true);
    out
}

pub fn print_unformatted(value: &JsonValue) -> String {
    let mut out = String::new();
    print_recursive(value, &mut out, 0, false);
    out
}

fn print_recursive(value: &JsonValue, out: &mut String, depth: usize, formatted: bool) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(true) => out.push_str("true"),
        JsonValue::Bool(false) => out.push_str("false"),
        JsonValue::Number(n) => {
            out.push_str(&n.to_string());
        }
        JsonValue::String(s) => print_string(s, out),
        JsonValue::Raw(s) => out.push_str(s),
        JsonValue::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                    if formatted {
                        out.push(' ');
                    }
                }
                print_recursive(item, out, depth + 1, formatted);
            }
            out.push(']');
        }
        JsonValue::Object(obj) => {
            out.push('{');
            if !obj.is_empty() {
                if formatted {
                    out.push('\n');
                }
                for (i, (key, value)) in obj.iter().enumerate() {
                    if formatted {
                        indent(out, depth + 1);
                    }
                    print_string(key, out);
                    out.push(':');
                    if formatted {
                        out.push('\t');
                    }
                    print_recursive(value, out, depth + 1, formatted);
                    if i < obj.len() - 1 {
                        out.push(',');
                        if formatted {
                            out.push('\n');
                        }
                    }
                }
                if formatted {
                    out.push('\n');
                    indent(out, depth);
                }
            }
            out.push('}');
        }
    }
}

fn indent(out: &mut String, depth: usize) {
    for _ in 0..depth {
        out.push('\t');
    }
}

fn print_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
