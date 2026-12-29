use crate::{Number, Value};

/// Render a value as JSON.
pub fn print(value: &Value, format: bool) -> String {
    let mut output = String::new();
    print_value(value, &mut output, format, 0);
    output
}

fn print_value(value: &Value, output: &mut String, format: bool, depth: usize) {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(false) => output.push_str("false"),
        Value::Bool(true) => output.push_str("true"),
        Value::Number(n) => output.push_str(&format_number(n)),
        Value::String(s) => print_string(s, output),
        Value::Raw(s) => output.push_str(s),
        Value::Array(a) => print_array(a, output, format, depth),
        Value::Object(o) => print_object(o, output, format, depth),
    }
}

fn format_number(n: &Number) -> String {
    let d = n.as_f64();
    if d.is_nan() || d.is_infinite() {
        return "null".to_string();
    }
    if d == 0.0 {
        return "0".to_string();
    }
    let int_val = n.as_i32();
    if d == f64::from(int_val) {
        return format!("{}", int_val);
    }

    // Mimic cJSON: try 15 significant digits, fall back to 17 if round-trip fails.
    let s = format_cjson_g(d, 15);
    if round_trips(d, &s) {
        return s;
    }
    format_cjson_g(d, 17)
}

/// Format a non-zero finite `f64` using C-style `%1.pg` rules:
/// - up to `precision` significant digits,
/// - trailing zeros (and the decimal point when appropriate) are stripped,
/// - scientific notation is used when the exponent is < -4 or >= precision.
fn format_cjson_g(d: f64, precision: usize) -> String {
    let abs_d = d.abs();
    let e = abs_d.log10().floor() as i32;

    if -4 <= e && e < precision as i32 {
        // Fixed-point notation.
        let decimal_places = (precision as i32 - 1 - e).max(0) as usize;
        let s = format!("{:.*}", decimal_places, d);
        strip_trailing_zeros_fixed(&s)
    } else {
        // Scientific notation.
        let frac_digits = precision.saturating_sub(1);
        let s = format!("{:.*e}", frac_digits, d);
        strip_trailing_zeros_scientific(&s)
    }
}

fn strip_trailing_zeros_fixed(s: &str) -> String {
    if let Some(dot) = s.find('.') {
        let mut end = s.len();
        while end > dot + 1 && s.as_bytes()[end - 1] == b'0' {
            end -= 1;
        }
        if end == dot + 1 {
            // Drop the decimal point as well.
            s[..dot].to_string()
        } else {
            s[..end].to_string()
        }
    } else {
        s.to_string()
    }
}

fn strip_trailing_zeros_scientific(s: &str) -> String {
    let exp_pos = s
        .find('e')
        .unwrap_or_else(|| s.find('E').expect("scientific format has e"));
    let mantissa = strip_trailing_zeros_fixed(&s[..exp_pos]);
    let exponent = &s[exp_pos + 1..];
    let exponent = exponent
        .parse::<i32>()
        .expect("scientific exponent is numeric");
    format!("{mantissa}e{exponent:+03}")
}

fn round_trips(d: f64, s: &str) -> bool {
    s.parse::<f64>().is_ok_and(|parsed| compare_double(parsed, d))
}

fn compare_double(a: f64, b: f64) -> bool {
    let max_val = a.abs().max(b.abs());
    (a - b).abs() <= max_val * f64::EPSILON
}

fn print_string(s: &str, output: &mut String) {
    output.push('"');
    for c in s.chars() {
        match c {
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

fn print_array(a: &[Value], output: &mut String, format: bool, depth: usize) {
    output.push('[');
    for (i, item) in a.iter().enumerate() {
        if i > 0 {
            output.push(',');
            if format {
                output.push(' ');
            }
        }
        print_value(item, output, format, depth + 1);
    }
    output.push(']');
}

fn print_object(o: &[(String, Value)], output: &mut String, format: bool, depth: usize) {
    output.push('{');
    if format {
        output.push('\n');
    }
    let new_depth = depth + 1;
    for (i, (key, value)) in o.iter().enumerate() {
        if format {
            for _ in 0..new_depth {
                output.push('\t');
            }
        }
        print_string(key, output);
        if format {
            output.push_str(":\t");
        } else {
            output.push(':');
        }
        print_value(value, output, format, new_depth);
        if i + 1 < o.len() {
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
