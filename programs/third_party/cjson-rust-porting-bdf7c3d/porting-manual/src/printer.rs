use crate::JsonValue;
use std::fmt::Write;

pub fn print_formatted(value: &JsonValue) -> String {
    let mut s = String::new();
    print_value(value, &mut s, 0, true);
    s
}

pub fn print_unformatted(value: &JsonValue) -> String {
    let mut s = String::new();
    print_value(value, &mut s, 0, false);
    s
}

pub fn print_buffered(value: &JsonValue, buf: &mut String, formatted: bool) -> usize {
    print_value(value, buf, 0, formatted);
    buf.len()
}

fn print_string(s: &str, buf: &mut String) {
    buf.push('"');
    for ch in s.chars() {
        match ch {
            '"' => buf.push_str("\\\""),
            '\\' => buf.push_str("\\\\"),
            '\u{08}' => buf.push_str("\\b"),
            '\u{0C}' => buf.push_str("\\f"),
            '\n' => buf.push_str("\\n"),
            '\r' => buf.push_str("\\r"),
            '\t' => buf.push_str("\\t"),
            c if (c as u32) < 32 => {
                write!(buf, "\\u{:04x}", c as u32).unwrap();
            }
            c => buf.push(c),
        }
    }
    buf.push('"');
}

fn print_number(n: f64, buf: &mut String) {
    if n.is_nan() || n.is_infinite() {
        buf.push_str("null");
        return;
    }

    // Intero nel range i64
    if n == n.trunc() && n.abs() < i64::MAX as f64 {
        write!(buf, "{}", n as i64).expect("write error");
        return;
    }

    // Prova 15 cifre significative, fallback a 17
    let s = format_g(n, 15);
    if let Ok(reparsed) = s.parse::<f64>()
        && reparsed == n {
            buf.push_str(&s);
            return;
        }
    buf.push_str(&format_g(n, 17));
}

/// Replica %1.{prec}g del C
fn format_g(n: f64, prec: usize) -> String {
    // 1. Formatta in scientific con prec-1 decimali
    let s = format!("{:.width$e}", n, width = prec - 1);

    // 2. Splitta mantissa e esponente
    let (mantissa, exp_str) = s.split_once('e').unwrap();
    let exp: i32 = exp_str.parse().unwrap();

    // 3. Separa segno e cifre
    let (sign, digits_with_dot) = if let Some(stripped) = mantissa.strip_prefix('-') {
        ("-", stripped)
    } else {
        ("", mantissa)
    };

    // 4. Rimuovi il punto → cifre pure
    let digits: String = digits_with_dot.replace('.', "");

    // 5. Scegli notazione
    let raw = if exp >= -4 && exp < prec as i32 {
        // Fixed-point: il punto va dopo (exp+1) cifre dall'inizio
        let dot_pos = exp + 1; // puo' essere negativo per numeri piccoli
        if dot_pos <= 0 {
            // Numero piccolo: 0.00...cifre (zeri iniziali dopo il punto)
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
        // Scientifica: mantissa (strip zeri) + e + esponente
        let mantissa_fixed = if digits.len() > 1 {
            format!("{}.{}", &digits[..1], &digits[1..])
        } else {
            digits.clone()
        };
        let stripped = strip_trailing_zeros(&mantissa_fixed);
        return format!("{}{}e{}", sign, stripped, exp);
    };

    // 6. Strip zeri trailing
    let stripped = strip_trailing_zeros(&raw);
    format!("{}{}", sign, stripped)
}

fn strip_trailing_zeros(s: &str) -> String {
    if s.find('.').is_some() {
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

fn print_value(value: &JsonValue, buf: &mut String, depth: usize, fmt: bool) {
    match value {
        JsonValue::Null => buf.push_str("null"),
        JsonValue::Bool(true) => buf.push_str("true"),
        JsonValue::Bool(false) => buf.push_str("false"),
        JsonValue::Number(n) => print_number(*n, buf),
        JsonValue::String(s) => print_string(s, buf),
        JsonValue::Array(items) => print_array(items, buf, depth, fmt),
        JsonValue::Object(entries) => print_object(entries, buf, depth, fmt),
    }
}

fn print_array(items: &[JsonValue], buf: &mut String, depth: usize, fmt: bool) {
    buf.push('[');
    let child_depth = depth + 1;
    for (i, item) in items.iter().enumerate() {
        print_value(item, buf, child_depth, fmt);
        if i < items.len() - 1 {
            buf.push(',');
            if fmt {
                buf.push(' ');
            }
        }
    }
    buf.push(']');
}

fn print_object(entries: &[(String, JsonValue)], buf: &mut String, depth: usize, fmt: bool) {
    buf.push('{');
    let child_depth = depth + 1;
    if fmt {
        buf.push('\n');
    }

    for (i, (key, value)) in entries.iter().enumerate() {
        if fmt {
            for _ in 0..child_depth {
                buf.push('\t');
            }
        }
        print_string(key, buf);
        buf.push(':');
        if fmt {
            buf.push('\t');
        }
        print_value(value, buf, child_depth, fmt);

        if i < entries.len() - 1 {
            buf.push(',');
        }
        if fmt {
            buf.push('\n');
        }
    }

    if fmt {
        for _ in 0..depth {
            buf.push('\t');
        }
    }
    buf.push('}');
}
