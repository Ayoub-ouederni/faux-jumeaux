//! JSON printer/serializer (formatted and compact variants).

use crate::Value;

/// Serialize a value to a formatted JSON string using cJSON-style tabs.
#[must_use]
pub fn print(value: &Value) -> String {
    let mut output = String::new();
    print_value(value, &mut output, true, 0);
    output
}

/// Serialize a value to a compact JSON string.
#[must_use]
pub fn print_unformatted(value: &Value) -> String {
    let mut output = String::new();
    print_value(value, &mut output, false, 0);
    output
}

fn print_value(value: &Value, output: &mut String, format: bool, depth: usize) {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(true) => output.push_str("true"),
        Value::Bool(false) => output.push_str("false"),
        Value::Number(n) => print_number(*n, output),
        Value::String(s) => print_string(s, output),
        Value::Raw(s) => output.push_str(s),
        Value::Array(items) => print_array(items, output, format, depth),
        Value::Object(members) => print_object(members, output, format, depth),
    }
}

fn print_number(n: f64, output: &mut String) {
    if !n.is_finite() {
        output.push_str("null");
        return;
    }

    // Match cJSON: print as integer only when the value fits in and equals an `i32`.
    let int_value = n as i32;
    if n == f64::from(int_value) {
        output.push_str(&int_value.to_string());
        return;
    }

    let abs_n = n.abs();
    let exponent = if abs_n == 0.0 {
        0
    } else {
        abs_n.log10().floor() as i32
    };

    // cJSON uses `%1.15g`: scientific notation when the exponent is outside
    // the range [-4, 15).
    if !(-4..15).contains(&exponent) {
        let mut formatted = format_scientific(n, 15);
        if parse_back(&formatted) != n {
            formatted = format_scientific(n, 17);
        }
        output.push_str(&formatted);
    } else {
        // Rust's default `Display` gives the shortest round-trip decimal.
        output.push_str(&format!("{}", n));
    }
}

/// Format `n` with the given number of significant figures in scientific
/// notation and convert the result to cJSON's `%g` style ("1e+20").
fn format_scientific(n: f64, significant_figures: usize) -> String {
    let precision = significant_figures.saturating_sub(1);
    let formatted = format!("{:.precision$e}", n, precision = precision);
    let e_pos = formatted.find('e').unwrap();
    let mantissa = strip_trailing_zeros(&formatted[..e_pos]);
    let exp_value: i32 = formatted[e_pos + 1..].parse().unwrap();
    format!("{}e{:+}", mantissa, exp_value)
}

/// Parse a cJSON-style scientific number back to `f64`.
fn parse_back(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(f64::NAN)
}

/// Remove trailing zeros and a trailing decimal point introduced by fixed
/// precision formatting.
fn strip_trailing_zeros(formatted: &str) -> String {
    if let Some(dot_pos) = formatted.find('.') {
        let int_part = &formatted[..dot_pos];
        let frac_part = &formatted[dot_pos + 1..];
        let trimmed = frac_part.trim_end_matches('0');
        if trimmed.is_empty() {
            int_part.to_owned()
        } else {
            format!("{}.{}", int_part, trimmed)
        }
    } else {
        formatted.to_owned()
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

fn print_array(items: &[Value], output: &mut String, format: bool, depth: usize) {
    output.push('[');
    for (i, item) in items.iter().enumerate() {
        print_value(item, output, format, depth + 1);
        if i + 1 < items.len() {
            output.push(',');
            if format {
                output.push(' ');
            }
        }
    }
    output.push(']');
}

fn print_object(members: &[(String, Value)], output: &mut String, format: bool, depth: usize) {
    output.push('{');
    if format {
        output.push('\n');
    }

    for (i, (key, value)) in members.iter().enumerate() {
        if format {
            for _ in 0..(depth + 1) {
                output.push('\t');
            }
        }

        print_string(key, output);
        output.push(':');
        if format {
            output.push('\t');
        }
        print_value(value, output, format, depth + 1);

        if i + 1 < members.len() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_primitives() {
        assert_eq!(print(&Value::Null), "null");
        assert_eq!(print(&Value::Bool(true)), "true");
        assert_eq!(print(&Value::Bool(false)), "false");
        assert_eq!(print(&Value::Number(42.0)), "42");
        assert_eq!(print(&Value::Number(3.25)), "3.25");
    }

    #[test]
    fn print_string_escapes() {
        let v = Value::String("a\nb\tc\"d".to_owned());
        assert_eq!(print_unformatted(&v), r#""a\nb\tc\"d""#);
    }

    #[test]
    fn print_array() {
        let v = Value::Array(vec![Value::Number(1.0), Value::Number(2.0)]);
        assert_eq!(print_unformatted(&v), "[1,2]");
    }

    #[test]
    fn print_object() {
        let v = Value::Object(vec![("a".to_owned(), Value::Number(1.0))]);
        assert_eq!(print_unformatted(&v), r#"{"a":1}"#);
    }
}
