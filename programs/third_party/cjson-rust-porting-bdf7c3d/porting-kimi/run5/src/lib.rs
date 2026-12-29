//! A Rust port of the cJSON core library.
//!
//! This crate provides parsing, printing, and manipulation of JSON values
//! using an idiomatic, enum-based representation.

use std::fmt;

mod parser;
mod printer;

/// Maximum nesting depth for arrays and objects. Matches cJSON's default.
pub const NESTING_LIMIT: usize = 1000;

/// Errors that can occur while parsing JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input ended unexpectedly.
    UnexpectedEnd { position: usize },
    /// Invalid syntax at the given position.
    InvalidSyntax {
        position: usize,
        message: &'static str,
    },
    /// Invalid escape sequence or Unicode code point.
    InvalidEscape { position: usize },
    /// A number could not be parsed.
    InvalidNumber { position: usize, value: String },
    /// Input exceeded the maximum nesting depth.
    TooDeeplyNested { position: usize },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnexpectedEnd { position } => {
                write!(f, "unexpected end of input at position {position}")
            }
            Error::InvalidSyntax { position, message } => {
                write!(f, "invalid syntax at position {position}: {message}")
            }
            Error::InvalidEscape { position } => {
                write!(f, "invalid escape sequence at position {position}")
            }
            Error::InvalidNumber { position, value } => {
                write!(f, "invalid number '{value}' at position {position}")
            }
            Error::TooDeeplyNested { position } => {
                write!(f, "too deeply nested at position {position}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// A JSON number, mirroring cJSON's dual valuedouble/valueint behavior.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Number {
    value: f64,
    int_value: i32,
}

impl Number {
    /// Create a number from an `f64`.
    pub fn from_f64(value: f64) -> Self {
        let int_value = saturate_i32(value);
        Self { value, int_value }
    }

    /// Create a number from an `i32`.
    pub fn from_i32(value: i32) -> Self {
        Self {
            value: f64::from(value),
            int_value: value,
        }
    }

    /// The floating-point value.
    pub fn as_f64(&self) -> f64 {
        self.value
    }

    /// The saturated integer value.
    pub fn as_i32(&self) -> i32 {
        self.int_value
    }
}

fn saturate_i32(value: f64) -> i32 {
    if value >= f64::from(i32::MAX) {
        i32::MAX
    } else if value <= f64::from(i32::MIN) {
        i32::MIN
    } else {
        value as i32
    }
}

/// A JSON value.
///
/// Arrays and objects use `Vec` to preserve insertion order, matching cJSON's
/// linked-list semantics (including the possibility of duplicate object keys).
#[derive(Debug, Clone, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    /// Raw JSON text that is inserted verbatim when printed.
    Raw(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    // Constructors

    /// Create a JSON null value.
    pub fn null() -> Self {
        Value::Null
    }

    /// Create a JSON boolean value.
    pub fn bool(value: bool) -> Self {
        Value::Bool(value)
    }

    /// Create a JSON number from an `f64`.
    pub fn number(value: f64) -> Self {
        Value::Number(Number::from_f64(value))
    }

    /// Create a JSON string value.
    pub fn string(value: impl Into<String>) -> Self {
        Value::String(value.into())
    }

    /// Create a raw JSON value that is printed verbatim.
    pub fn raw(value: impl Into<String>) -> Self {
        Value::Raw(value.into())
    }

    /// Create an empty JSON array.
    pub fn array() -> Self {
        Value::Array(Vec::new())
    }

    /// Create an empty JSON object.
    pub fn object() -> Self {
        Value::Object(Vec::new())
    }

    // Type checks

    /// Returns `true` if the value is `Null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Returns `true` if the value is a boolean.
    pub fn is_bool(&self) -> bool {
        matches!(self, Value::Bool(_))
    }

    /// Returns `true` if the value is the boolean `true`.
    pub fn is_true(&self) -> bool {
        matches!(self, Value::Bool(true))
    }

    /// Returns `true` if the value is the boolean `false`.
    pub fn is_false(&self) -> bool {
        matches!(self, Value::Bool(false))
    }

    /// Returns `true` if the value is a number.
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_))
    }

    /// Returns `true` if the value is a string.
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    /// Returns `true` if the value is raw JSON text.
    pub fn is_raw(&self) -> bool {
        matches!(self, Value::Raw(_))
    }

    /// Returns `true` if the value is an array.
    pub fn is_array(&self) -> bool {
        matches!(self, Value::Array(_))
    }

    /// Returns `true` if the value is an object.
    pub fn is_object(&self) -> bool {
        matches!(self, Value::Object(_))
    }

    // Accessors

    /// Access the value as a boolean.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Access the value as an `f64`.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(n.as_f64()),
            _ => None,
        }
    }

    /// Access the value as a saturated `i32`.
    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Value::Number(n) => Some(n.as_i32()),
            _ => None,
        }
    }

    /// Access the value as a string slice.
    ///
    /// Works for both `String` and `Raw` values.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s.as_str()),
            Value::Raw(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Access the value as an array slice.
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    /// Mutably access the value as an array.
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Access the value as an object slice.
    pub fn as_object(&self) -> Option<&[(String, Value)]> {
        match self {
            Value::Object(o) => Some(o.as_slice()),
            _ => None,
        }
    }

    /// Mutably access the value as an object.
    pub fn as_object_mut(&mut self) -> Option<&mut Vec<(String, Value)>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    // Length helpers

    /// Returns the number of items in an array or object, or `0` otherwise.
    pub fn len(&self) -> usize {
        match self {
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            _ => 0,
        }
    }

    /// Returns `true` if the value is an empty array or object.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    // Array helpers

    /// Returns the array item at `index`.
    pub fn get(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Array(a) => a.get(index),
            _ => None,
        }
    }

    /// Returns a mutable reference to the array item at `index`.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Value> {
        match self {
            Value::Array(a) => a.get_mut(index),
            _ => None,
        }
    }

    // Object helpers - case sensitive

    /// Returns the object value for the given key (case-sensitive).
    pub fn get_key(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(o) => o.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Returns a mutable reference to the object value for the given key (case-sensitive).
    pub fn get_key_mut(&mut self, key: &str) -> Option<&mut Value> {
        match self {
            Value::Object(o) => o.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Returns `true` if the object contains the given key (case-sensitive).
    pub fn has_key(&self, key: &str) -> bool {
        self.get_key(key).is_some()
    }

    // Object helpers - case insensitive

    /// Returns the object value for the given key (case-insensitive).
    pub fn get_key_case_insensitive(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(o) => o
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// Returns `true` if the object contains the given key (case-insensitive).
    pub fn has_key_case_insensitive(&self, key: &str) -> bool {
        self.get_key_case_insensitive(key).is_some()
    }

    // Mutation helpers

    /// Append an item to an array.
    pub fn add_item(&mut self, item: Value) -> bool {
        match self {
            Value::Array(a) => {
                a.push(item);
                true
            }
            _ => false,
        }
    }

    /// Insert a key/value pair into an object.
    pub fn add_item_to_object(&mut self, key: impl Into<String>, item: Value) -> bool {
        match self {
            Value::Object(o) => {
                o.push((key.into(), item));
                true
            }
            _ => false,
        }
    }

    /// Insert an item into an array at `index`, shifting later items right.
    pub fn insert_item(&mut self, index: usize, item: Value) -> bool {
        match self {
            Value::Array(a) => {
                if index > a.len() {
                    return false;
                }
                a.insert(index, item);
                true
            }
            _ => false,
        }
    }

    /// Remove and return the array item at `index`.
    pub fn remove_item(&mut self, index: usize) -> Option<Value> {
        match self {
            Value::Array(a) => {
                if index < a.len() {
                    Some(a.remove(index))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Remove and return the object value for the given key (case-sensitive).
    pub fn remove_key(&mut self, key: &str) -> Option<Value> {
        match self {
            Value::Object(o) => o.iter().position(|(k, _)| k == key).map(|pos| o.remove(pos).1),
            _ => None,
        }
    }

    /// Replace the array item at `index`.
    pub fn replace_item(&mut self, index: usize, item: Value) -> Option<Value> {
        match self {
            Value::Array(a) => {
                if index < a.len() {
                    Some(std::mem::replace(&mut a[index], item))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Replace the object value for the given key (case-sensitive).
    pub fn replace_key(&mut self, key: &str, item: Value) -> Option<Value> {
        match self {
            Value::Object(o) => {
                if let Some(pos) = o.iter().position(|(k, _)| k == key) {
                    Some(std::mem::replace(&mut o[pos].1, item))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    // Printing

    /// Render the value as formatted JSON.
    pub fn print(&self) -> String {
        printer::print(self, true)
    }

    /// Render the value as compact JSON.
    pub fn print_unformatted(&self) -> String {
        printer::print(self, false)
    }

    /// Render the value into a string with the given formatting hint.
    ///
    /// The `prebuffer` argument is ignored; it is kept for API compatibility
    /// with cJSON's `cJSON_PrintBuffered`.
    pub fn print_buffered(&self, _prebuffer: usize, formatted: bool) -> String {
        printer::print(self, formatted)
    }

    /// Recursively compare two values for equality.
    ///
    /// If `case_sensitive` is `false`, object keys are compared ignoring ASCII case.
    pub fn compare(&self, other: &Value, case_sensitive: bool) -> bool {
        compare_values(self, other, case_sensitive)
    }
}

impl PartialEq for Value {
    /// Equality uses case-sensitive object key comparison and epsilon-based
    /// floating-point comparison.
    fn eq(&self, other: &Self) -> bool {
        self.compare(other, true)
    }
}

/// Parse a JSON string into a `Value`.
///
/// Allows trailing data after the JSON value (cJSON's default behavior).
pub fn parse(input: &str) -> Result<Value, Error> {
    parser::parse(input, false).map(|(v, _)| v)
}

/// Parse a JSON string with options.
///
/// If `require_null_terminated` is `true`, the input must end exactly after
/// the JSON value (after optional whitespace). Returns the parsed value and
/// the byte position of the first unconsumed character.
pub fn parse_with_opts(
    input: &str,
    require_null_terminated: bool,
) -> Result<(Value, usize), Error> {
    parser::parse(input, require_null_terminated)
}

// Free-function constructors

/// Create a JSON null value.
pub fn null() -> Value {
    Value::Null
}

/// Create a JSON boolean value.
pub fn bool(value: bool) -> Value {
    Value::Bool(value)
}

/// Create a JSON number from an `f64`.
pub fn number(value: f64) -> Value {
    Value::Number(Number::from_f64(value))
}

/// Create a JSON string value.
pub fn string(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

/// Create a raw JSON value that is printed verbatim.
pub fn raw(value: impl Into<String>) -> Value {
    Value::Raw(value.into())
}

/// Create an empty JSON array.
pub fn array() -> Value {
    Value::Array(Vec::new())
}

/// Create an empty JSON object.
pub fn object() -> Value {
    Value::Object(Vec::new())
}

/// Create an array of `i32` numbers.
pub fn int_array(numbers: &[i32]) -> Value {
    Value::Array(
        numbers
            .iter()
            .map(|&n| Value::Number(Number::from_i32(n)))
            .collect(),
    )
}

/// Create an array of `f32` numbers.
pub fn float_array(numbers: &[f32]) -> Value {
    Value::Array(
        numbers
            .iter()
            .map(|&n| Value::Number(Number::from_f64(f64::from(n))))
            .collect(),
    )
}

/// Create an array of `f64` numbers.
pub fn double_array(numbers: &[f64]) -> Value {
    Value::Array(
        numbers
            .iter()
            .map(|&n| Value::Number(Number::from_f64(n)))
            .collect(),
    )
}

/// Create an array of strings.
pub fn string_array(strings: &[impl AsRef<str>]) -> Value {
    Value::Array(
        strings
            .iter()
            .map(|s| Value::String(s.as_ref().to_string()))
            .collect(),
    )
}

/// Remove whitespace and comments from a JSON string.
///
/// Single-line `//` and multi-line `/* */` comments are stripped, matching
/// cJSON's `cJSON_Minify` behavior.
pub fn minify(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' | '\r' | '\n' => {}
            '/' => match chars.peek() {
                Some(&'/') => {
                    chars.next();
                    for c2 in chars.by_ref() {
                        if c2 == '\n' {
                            break;
                        }
                    }
                }
                Some(&'*') => {
                    chars.next();
                    while let Some(c2) = chars.next() {
                        if c2 == '*' && chars.peek() == Some(&'/') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => output.push(c),
            },
            '"' => {
                output.push(c);
                loop {
                    match chars.next() {
                        Some('\\') => {
                            output.push('\\');
                            if let Some(next) = chars.next() {
                                output.push(next);
                            }
                        }
                        Some('"') => {
                            output.push('"');
                            break;
                        }
                        Some(other) => output.push(other),
                        None => break,
                    }
                }
            }
            other => output.push(other),
        }
    }
    output
}

/// Create a shallow or deep duplicate of a value.
///
/// When `recurse` is `true`, this is equivalent to [`Value::clone`]. When
/// `false`, arrays and objects are duplicated as empty containers.
pub fn duplicate(item: &Value, recurse: bool) -> Value {
    if recurse {
        item.clone()
    } else {
        match item {
            Value::Null => Value::Null,
            Value::Bool(b) => Value::Bool(*b),
            Value::Number(n) => Value::Number(*n),
            Value::String(s) => Value::String(s.clone()),
            Value::Raw(s) => Value::Raw(s.clone()),
            Value::Array(_) => Value::Array(Vec::new()),
            Value::Object(_) => Value::Object(Vec::new()),
        }
    }
}

// Internal helpers

fn find_value<'a>(
    obj: &'a [(String, Value)],
    key: &str,
    case_sensitive: bool,
) -> Option<&'a Value> {
    if case_sensitive {
        obj.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    } else {
        obj.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v)
    }
}

fn compare_values(a: &Value, b: &Value, case_sensitive: bool) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => compare_double(a.as_f64(), b.as_f64()),
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Raw(a), Value::Raw(b)) => a == b,
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| compare_values(x, y, case_sensitive))
        }
        (Value::Object(a), Value::Object(b)) => {
            if a.len() != b.len() {
                return false;
            }
            a.iter().all(|(k, v)| {
                find_value(b, k.as_str(), case_sensitive)
                    .is_some_and(|bv| compare_values(v, bv, case_sensitive))
            }) && b.iter().all(|(k, v)| {
                find_value(a, k.as_str(), case_sensitive)
                    .is_some_and(|av| compare_values(v, av, case_sensitive))
            })
        }
        _ => false,
    }
}

fn compare_double(a: f64, b: f64) -> bool {
    let max_val = a.abs().max(b.abs());
    (a - b).abs() <= max_val * f64::EPSILON
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_and_accessors() {
        let mut obj = Value::object();
        assert!(obj.add_item_to_object("answer", Value::number(42.0)));
        assert_eq!(obj.get_key("answer").and_then(|v| v.as_i32()), Some(42));
        assert!(obj.has_key("answer"));

        let mut arr = Value::array();
        assert!(arr.add_item(Value::string("hello")));
        assert_eq!(arr.get(0).and_then(|v| v.as_str()), Some("hello"));
    }

    #[test]
    fn parse_basic_types() {
        assert_eq!(parse("null").unwrap(), Value::Null);
        assert_eq!(parse("true").unwrap(), Value::Bool(true));
        assert_eq!(parse("false").unwrap(), Value::Bool(false));
        assert_eq!(parse("42").unwrap().as_i32(), Some(42));
        assert_eq!(parse("\"hello\"").unwrap(), Value::string("hello"));
    }

    #[test]
    fn parse_array_and_object() {
        let v = parse(r#"[1, "two", true, null]"#).unwrap();
        assert!(v.is_array());
        assert_eq!(v.len(), 4);

        let v = parse(r#"{"a": 1, "b": [2, 3]}"#).unwrap();
        assert!(v.is_object());
        assert_eq!(v.get_key("a").and_then(|x| x.as_i32()), Some(1));
    }

    #[test]
    fn unicode_escapes() {
        let v = parse(r#""\u0041\u0042\u0043""#).unwrap();
        assert_eq!(v, Value::string("ABC"));

        let v = parse(r#""\uD83D\uDE00""#).unwrap(); // surrogate pair
        assert_eq!(v, Value::string("\u{1F600}"));
    }

    #[test]
    fn print_round_trip() {
        let input = r#"{"a":[1,2,3],"b":{"c":"d"}}"#;
        let v = parse(input).unwrap();
        let compact = v.print_unformatted();
        let v2 = parse(&compact).unwrap();
        assert_eq!(v, v2);
    }

    #[test]
    fn formatted_output_matches_cjson_style() {
        let v = parse(r#"{"a":1,"b":[2,3]}"#).unwrap();
        assert_eq!(
            v.print(),
            "{\n\t\"a\":\t1,\n\t\"b\":\t[2, 3]\n}"
        );
    }

    #[test]
    fn invalid_json_returns_error() {
        assert!(parse("{").is_err());
        assert!(parse("[1,]").is_err());
        assert!(parse("invalid").is_err());
    }

    #[test]
    fn bom_is_skipped() {
        let input = "\u{FEFF}{\"a\":1}";
        let v = parse(input).unwrap();
        assert_eq!(v.get_key("a").and_then(|x| x.as_i32()), Some(1));
    }

    #[test]
    fn number_edge_cases() {
        assert_eq!(Value::number(f64::NAN).print_unformatted(), "null");
        assert_eq!(Value::number(f64::INFINITY).print_unformatted(), "null");
        assert_eq!(Value::number(-0.0).print_unformatted(), "0");
        assert_eq!(Value::number(1.23e20).print_unformatted(), "1.23e+20");
        assert_eq!(Value::number(1e-10).print_unformatted(), "1e-10");
        assert_eq!(Value::number(0.00001).print_unformatted(), "1e-05");
    }
}
