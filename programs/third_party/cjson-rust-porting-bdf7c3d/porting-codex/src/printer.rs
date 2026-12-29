use crate::{saturated_i32, CJson, PrintError};

pub(crate) fn print(
    value: &CJson,
    formatted: bool,
    capacity: usize,
) -> Result<String, PrintError> {
    let mut printer = Printer {
        output: String::with_capacity(capacity),
        formatted,
        depth: 0,
    };
    printer.print_value(value)?;
    Ok(printer.output)
}

struct Printer {
    output: String,
    formatted: bool,
    depth: usize,
}

impl Printer {
    fn print_value(&mut self, value: &CJson) -> Result<(), PrintError> {
        match value {
            CJson::Invalid => Err(PrintError::InvalidValue),
            CJson::Null => {
                self.output.push_str("null");
                Ok(())
            }
            CJson::Bool(true) => {
                self.output.push_str("true");
                Ok(())
            }
            CJson::Bool(false) => {
                self.output.push_str("false");
                Ok(())
            }
            CJson::Number(number) => {
                self.output.push_str(&format_number(*number));
                Ok(())
            }
            CJson::String(value) => {
                self.print_string(value);
                Ok(())
            }
            CJson::Array(items) => self.print_array(items),
            CJson::Object(entries) => self.print_object(entries),
            CJson::Raw(raw) => {
                self.output.push_str(raw);
                Ok(())
            }
        }
    }

    fn print_array(&mut self, items: &[CJson]) -> Result<(), PrintError> {
        self.output.push('[');
        self.depth += 1;
        for (index, item) in items.iter().enumerate() {
            self.print_value(item)?;
            if index + 1 != items.len() {
                self.output.push(',');
                if self.formatted {
                    self.output.push(' ');
                }
            }
        }
        self.depth -= 1;
        self.output.push(']');
        Ok(())
    }

    fn print_object(&mut self, entries: &[crate::CJsonEntry]) -> Result<(), PrintError> {
        self.output.push('{');
        self.depth += 1;

        if self.formatted {
            self.output.push('\n');
        }

        for (index, entry) in entries.iter().enumerate() {
            if self.formatted {
                self.output
                    .extend(std::iter::repeat_n('\t', self.depth));
            }

            self.print_string(&entry.key);
            self.output.push(':');
            if self.formatted {
                self.output.push('\t');
            }
            self.print_value(&entry.value)?;

            if index + 1 != entries.len() {
                self.output.push(',');
            }
            if self.formatted {
                self.output.push('\n');
            }
        }

        if self.formatted && self.depth > 0 {
            self.output
                .extend(std::iter::repeat_n('\t', self.depth - 1));
        }

        self.depth -= 1;
        self.output.push('}');
        Ok(())
    }

    fn print_string(&mut self, value: &str) {
        self.output.push('"');
        for ch in value.chars() {
            match ch {
                '"' => self.output.push_str("\\\""),
                '\\' => self.output.push_str("\\\\"),
                '\u{0008}' => self.output.push_str("\\b"),
                '\u{000c}' => self.output.push_str("\\f"),
                '\n' => self.output.push_str("\\n"),
                '\r' => self.output.push_str("\\r"),
                '\t' => self.output.push_str("\\t"),
                ch if ch <= '\u{001f}' => {
                    use std::fmt::Write;
                    let _ = write!(self.output, "\\u{:04x}", ch as u32);
                }
                other => self.output.push(other),
            }
        }
        self.output.push('"');
    }
}

pub(crate) fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return "null".to_owned();
    }

    if value == 0.0 {
        return "0".to_owned();
    }

    let integer = saturated_i32(value);
    if value == integer as f64 {
        return integer.to_string();
    }

    let first = format_general(value, 15);
    if first
        .parse::<f64>()
        .ok()
        .filter(|parsed| crate::compare_numbers(*parsed, value))
        .is_some()
    {
        return first;
    }

    format_general(value, 17)
}

fn format_general(value: f64, precision: usize) -> String {
    let exponent = value.abs().log10().floor() as i32;

    if (-4..precision as i32).contains(&exponent) {
        let decimals = (precision as i32 - exponent - 1).max(0) as usize;
        let mut fixed = format!("{:.*}", decimals, value);
        trim_fixed(&mut fixed);
        fixed
    } else {
        let mut scientific = format!("{:.*e}", precision.saturating_sub(1), value);
        normalize_scientific(&mut scientific);
        scientific
    }
}

fn trim_fixed(value: &mut String) {
    if let Some(dot) = value.find('.') {
        let mut end = value.len();
        while end > dot + 1 && value.as_bytes()[end - 1] == b'0' {
            end -= 1;
        }
        if end > dot && value.as_bytes()[end - 1] == b'.' {
            end -= 1;
        }
        value.truncate(end);
    }

    if value == "-0" {
        value.clear();
        value.push('0');
    }
}

fn normalize_scientific(value: &mut String) {
    let Some(split) = value.find('e') else {
        return;
    };

    let mut mantissa = value[..split].to_owned();
    trim_fixed(&mut mantissa);

    let exponent = value[split + 1..].parse::<i32>().unwrap_or_default();
    *value = format!("{mantissa}e{exponent:+03}");
}

#[cfg(test)]
mod tests {
    use super::format_number;

    #[test]
    fn formats_numbers_like_cjson() {
        assert_eq!(format_number(0.123), "0.123");
        assert_eq!(format_number(10e-10), "1e-09");
        assert_eq!(format_number(10e11), "1000000000000");
        assert_eq!(format_number(123e127), "1.23e+129");
        assert_eq!(format_number(-10e20), "-1e+21");
    }
}
