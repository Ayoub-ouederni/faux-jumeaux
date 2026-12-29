use crate::JsonValue;
use std::fmt::Write;

pub fn print_formatted(value: &JsonValue) -> String {
    let mut buffer = String::with_capacity(256);
    print_value(value, &mut buffer, 0, true);
    buffer
}

pub fn print_compact(value: &JsonValue) -> String {
    let mut buffer = String::with_capacity(256);
    print_value(value, &mut buffer, 0, false);
    buffer
}

fn print_value(value: &JsonValue, buffer: &mut String, depth: usize, format: bool) {
    match value {
        JsonValue::Null => buffer.push_str("null"),
        JsonValue::Bool(true) => buffer.push_str("true"),
        JsonValue::Bool(false) => buffer.push_str("false"),
        JsonValue::Number(n) => print_number(*n, buffer),
        JsonValue::String(s) => print_string(s, buffer),
        JsonValue::Array(items) => print_array(items, buffer, depth, format),
        JsonValue::Object(items) => print_object(items, buffer, depth, format),
        JsonValue::Raw(s) => buffer.push_str(s),
    }
}

fn print_number(n: f64, buffer: &mut String) {
    if n.is_nan() || n.is_infinite() {
        buffer.push_str("null");
        return;
    }

    // Integer in i64 range
    if n == n.trunc() && n.abs() < i64::MAX as f64 {
        write!(buffer, "{}", n as i64).expect("write error");
        return;
    }

    // Try 15 significant digits first (matching C's %1.15g)
    let s = format_g(n, 15);
    if let Ok(reparsed) = s.parse::<f64>()
        && reparsed == n
    {
        buffer.push_str(&s);
        return;
    }

    // Fall back to 17 significant digits for full precision
    buffer.push_str(&format_g(n, 17));
}

/// Replica C's %1.{prec}g format
fn format_g(n: f64, prec: usize) -> String {
    // 1. Format in scientific with prec-1 decimal places = prec significant digits
    let s = format!("{:.width$e}", n, width = prec - 1);

    // 2. Split mantissa and exponent
    let (mantissa, exp_str) = s.split_once('e').unwrap();
    let exp: i32 = exp_str.parse().unwrap();

    // 3. Separate sign and digits
    let (sign, digits_with_dot) = if let Some(stripped) = mantissa.strip_prefix('-') {
        ("-", stripped)
    } else {
        ("", mantissa)
    };

    // 4. Remove the dot to get pure digits
    let digits: String = digits_with_dot.replace('.', "");

    // 5. Choose notation
    let raw = if exp >= -4 && exp < prec as i32 {
        // Fixed-point: decimal goes after (exp+1) digits from the start
        let dot_pos = exp + 1; // can be negative for small numbers
        if dot_pos <= 0 {
            // Small number: 0.00...digits (leading zeros after decimal)
            let leading_zeros = (-dot_pos) as usize;
            let mut r = String::from("0.");
            for _ in 0..leading_zeros {
                r.push('0');
            }
            r.push_str(&digits);
            r
        } else {
            let dp = dot_pos as usize;
            if dp >= digits.len() {
                digits.clone()
            } else {
                format!("{}.{}", &digits[..dp], &digits[dp..])
            }
        }
    } else {
        // Scientific: mantissa (strip zeros) + e + exponent
        let mantissa_fixed = if digits.len() > 1 {
            format!("{}.{}", &digits[..1], &digits[1..])
        } else {
            digits.clone()
        };
        let stripped = strip_trailing_zeros(&mantissa_fixed);
        return format!("{}{}e{}", sign, stripped, exp);
    };

    // 6. Strip trailing zeros
    let stripped = strip_trailing_zeros(&raw);
    format!("{}{}", sign, stripped)
}

fn strip_trailing_zeros(s: &str) -> String {
    if s.contains('.') {
        let trimmed = s.trim_end_matches('0');
        if let Some(stripped) = trimmed.strip_suffix('.') {
            stripped.to_string()
        } else {
            trimmed.to_string()
        }
    } else {
        s.to_string()
    }
}

fn print_string(s: &str, buffer: &mut String) {
    buffer.push('"');

    for ch in s.chars() {
        match ch {
            '"' => buffer.push_str("\\\""),
            '\\' => buffer.push_str("\\\\"),
            '\u{0008}' => buffer.push_str("\\b"),
            '\u{000C}' => buffer.push_str("\\f"),
            '\n' => buffer.push_str("\\n"),
            '\r' => buffer.push_str("\\r"),
            '\t' => buffer.push_str("\\t"),
            c if (c as u32) < 32 => {
                // Control characters: \u00XX
                buffer.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => buffer.push(c),
        }
    }

    buffer.push('"');
}

fn print_array(items: &[JsonValue], buffer: &mut String, depth: usize, format: bool) {
    buffer.push('[');

    for (i, item) in items.iter().enumerate() {
        print_value(item, buffer, depth + 1, format);
        if i + 1 < items.len() {
            buffer.push(',');
            if format {
                buffer.push(' ');
            }
        }
    }

    buffer.push(']');
}

fn print_object(items: &[(String, JsonValue)], buffer: &mut String, depth: usize, format: bool) {
    buffer.push('{');

    if format && !items.is_empty() {
        buffer.push('\n');
    }

    for (i, (key, value)) in items.iter().enumerate() {
        if format {
            for _ in 0..depth + 1 {
                buffer.push('\t');
            }
        }

        print_string(key, buffer);
        buffer.push(':');
        if format {
            buffer.push('\t');
        }
        print_value(value, buffer, depth + 1, format);

        if i + 1 < items.len() {
            buffer.push(',');
        }
        if format {
            buffer.push('\n');
        }
    }

    if format && !items.is_empty() {
        for _ in 0..depth {
            buffer.push('\t');
        }
    }
    buffer.push('}');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn print_null() {
        assert_eq!(print_compact(&JsonValue::Null), "null");
    }

    #[test]
    fn print_bool_true() {
        assert_eq!(print_compact(&JsonValue::Bool(true)), "true");
    }

    #[test]
    fn print_bool_false() {
        assert_eq!(print_compact(&JsonValue::Bool(false)), "false");
    }

    #[test]
    fn print_integer_number() {
        assert_eq!(print_compact(&JsonValue::Number(42.0)), "42");
    }

    #[test]
    fn print_negative_integer() {
        assert_eq!(print_compact(&JsonValue::Number(-7.0)), "-7");
    }

    #[test]
    fn print_zero() {
        assert_eq!(print_compact(&JsonValue::Number(0.0)), "0");
    }

    #[test]
    fn print_float() {
        let s = print_compact(&JsonValue::Number(3.14));
        let roundtrip: f64 = s.parse().unwrap();
        assert!((roundtrip - 3.14).abs() < 1e-15);
    }

    #[test]
    fn print_nan_as_null() {
        assert_eq!(print_compact(&JsonValue::Number(f64::NAN)), "null");
    }

    #[test]
    fn print_infinity_as_null() {
        assert_eq!(print_compact(&JsonValue::Number(f64::INFINITY)), "null");
    }

    #[test]
    fn print_simple_string() {
        assert_eq!(
            print_compact(&JsonValue::String("hello".to_string())),
            "\"hello\""
        );
    }

    #[test]
    fn print_string_with_escapes() {
        assert_eq!(
            print_compact(&JsonValue::String("a\nb".to_string())),
            "\"a\\nb\""
        );
    }

    #[test]
    fn print_string_with_control_char() {
        assert_eq!(
            print_compact(&JsonValue::String("\u{0001}".to_string())),
            "\"\\u0001\""
        );
    }

    #[test]
    fn print_empty_array() {
        assert_eq!(print_compact(&JsonValue::Array(vec![])), "[]");
    }

    #[test]
    fn print_simple_array() {
        let arr = JsonValue::Array(vec![
            JsonValue::Number(1.0),
            JsonValue::Number(2.0),
            JsonValue::Number(3.0),
        ]);
        assert_eq!(print_compact(&arr), "[1,2,3]");
    }

    #[test]
    fn print_formatted_array() {
        let arr = JsonValue::Array(vec![
            JsonValue::Number(1.0),
            JsonValue::Number(2.0),
        ]);
        assert_eq!(print_formatted(&arr), "[1, 2]");
    }

    #[test]
    fn print_empty_object() {
        assert_eq!(print_compact(&JsonValue::Object(vec![])), "{}");
    }

    #[test]
    fn print_simple_object_compact() {
        let obj = JsonValue::Object(vec![(
            "key".to_string(),
            JsonValue::String("value".to_string()),
        )]);
        assert_eq!(print_compact(&obj), "{\"key\":\"value\"}");
    }

    #[test]
    fn print_simple_object_formatted() {
        let obj = JsonValue::Object(vec![(
            "key".to_string(),
            JsonValue::String("value".to_string()),
        )]);
        assert_eq!(print_formatted(&obj), "{\n\t\"key\":\t\"value\"\n}");
    }

    #[test]
    fn print_raw() {
        let raw = JsonValue::Raw("[1,2,3]".to_string());
        assert_eq!(print_compact(&raw), "[1,2,3]");
    }

    #[test]
    fn format_g_large_integer_precision() {
        // Regression FINDING-3: format_g deve produrre le stesse ultime cifre
        // di C sprintf("%1.15g"), non arrotondare prematuramente.
        assert_eq!(print_compact(&JsonValue::Number(66666666666666666.0)), "66666666666666664");
        assert_eq!(print_compact(&JsonValue::Number(44444444444444444.0)), "44444444444444448");
    }

    #[test]
    fn format_g_small_decimal() {
        // Regression FINDING-4: (exp + 1) as usize wrappava per esponenti negativi,
        // producendo output errato per numeri piccoli in notazione fissa.
        assert_eq!(print_compact(&JsonValue::Number(0.0015)), "0.0015");
        assert_eq!(print_compact(&JsonValue::Number(0.00042)), "0.00042");
    }
}
