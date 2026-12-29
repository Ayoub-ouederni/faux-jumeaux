//! A Rust port of the cJSON core library.
//!
//! This crate provides parsing, printing, and manipulation of JSON values
//! with semantics matching the original cJSON C library.

#![deny(unsafe_code)]

use std::fmt;

mod parser;
mod printer;

pub use parser::{parse, parse_with_opts, ParseOptions};
pub use printer::{print, print_unformatted};

/// The maximum nesting depth supported by the parser.
pub const NESTING_LIMIT: usize = 1000;

/// Errors that can occur while parsing JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input was empty.
    EmptyInput,
    /// A syntax error occurred at the given byte offset.
    Syntax { position: usize, message: &'static str },
    /// The input exceeded the maximum supported nesting depth.
    TooDeeplyNested,
    /// A string escape sequence was invalid or incomplete.
    InvalidEscape { position: usize },
    /// A UTF-16 surrogate pair was invalid or incomplete.
    InvalidUnicode { position: usize },
    /// A numeric literal could not be parsed.
    InvalidNumber { position: usize },
    /// The input contained trailing data after a valid JSON value.
    TrailingData { position: usize },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::EmptyInput => write!(f, "empty input"),
            Error::Syntax { position, message } => {
                write!(f, "syntax error at byte {position}: {message}")
            }
            Error::TooDeeplyNested => write!(f, "input is too deeply nested"),
            Error::InvalidEscape { position } => {
                write!(f, "invalid escape sequence at byte {position}")
            }
            Error::InvalidUnicode { position } => {
                write!(f, "invalid unicode escape at byte {position}")
            }
            Error::InvalidNumber { position } => {
                write!(f, "invalid numeric literal at byte {position}")
            }
            Error::TrailingData { position } => {
                write!(f, "trailing data after value at byte {position}")
            }
        }
    }
}

impl std::error::Error for Error {}

/// A JSON value.
///
/// This enum mirrors the type system used by cJSON but uses Rust's type
/// system to ensure each variant carries the correct data.
#[derive(Debug, Clone, Default)]
pub enum Value {
    /// The JSON `null` value.
    #[default]
    Null,
    /// A JSON boolean.
    Bool(bool),
    /// A JSON number, stored as `f64` (matching cJSON's `valuedouble`).
    Number(f64),
    /// A JSON string.
    String(String),
    /// A JSON array. Order is preserved.
    Array(Vec<Value>),
    /// A JSON object. Order of members is preserved (as in cJSON).
    Object(Vec<(String, Value)>),
    /// A raw JSON fragment. When printed it is emitted verbatim.
    Raw(String),
}

impl Value {
    // ------------------------------------------------------------------
    // Constructors
    // ------------------------------------------------------------------

    /// Create a `null` value.
    #[must_use]
    pub fn null() -> Self {
        Value::Null
    }

    /// Create a boolean value.
    #[must_use]
    pub fn bool(value: bool) -> Self {
        Value::Bool(value)
    }

    /// Create a number value.
    #[must_use]
    pub fn number(value: f64) -> Self {
        Value::Number(value)
    }

    /// Create a string value.
    #[must_use]
    pub fn string(value: impl Into<String>) -> Self {
        Value::String(value.into())
    }

    /// Create a raw JSON value. The string is emitted verbatim when printed.
    #[must_use]
    pub fn raw(value: impl Into<String>) -> Self {
        Value::Raw(value.into())
    }

    /// Create an empty array value.
    #[must_use]
    pub fn array() -> Self {
        Value::Array(Vec::new())
    }

    /// Create an array value from an iterator of values.
    #[must_use]
    pub fn array_of(values: impl IntoIterator<Item = Self>) -> Self {
        Value::Array(values.into_iter().collect())
    }

    /// Create an empty object value.
    #[must_use]
    pub fn object() -> Self {
        Value::Object(Vec::new())
    }

    /// Create an object value from an iterator of key/value pairs.
    #[must_use]
    pub fn object_of(values: impl IntoIterator<Item = (impl Into<String>, Self)>) -> Self {
        Value::Object(
            values
                .into_iter()
                .map(|(k, v)| (k.into(), v))
                .collect(),
        )
    }

    // ------------------------------------------------------------------
    // Type predicates
    // ------------------------------------------------------------------

    /// Returns `true` if the value is `null`.
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Returns `true` if the value is a boolean.
    #[must_use]
    pub fn is_bool(&self) -> bool {
        matches!(self, Value::Bool(_))
    }

    /// Returns `true` if the value is the boolean `false`.
    #[must_use]
    pub fn is_false(&self) -> bool {
        matches!(self, Value::Bool(false))
    }

    /// Returns `true` if the value is the boolean `true`.
    #[must_use]
    pub fn is_true(&self) -> bool {
        matches!(self, Value::Bool(true))
    }

    /// Returns `true` if the value is a number.
    #[must_use]
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_))
    }

    /// Returns `true` if the value is a string.
    #[must_use]
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    /// Returns `true` if the value is an array.
    #[must_use]
    pub fn is_array(&self) -> bool {
        matches!(self, Value::Array(_))
    }

    /// Returns `true` if the value is an object.
    #[must_use]
    pub fn is_object(&self) -> bool {
        matches!(self, Value::Object(_))
    }

    /// Returns `true` if the value is a raw JSON fragment.
    #[must_use]
    pub fn is_raw(&self) -> bool {
        matches!(self, Value::Raw(_))
    }

    // ------------------------------------------------------------------
    // Value accessors
    // ------------------------------------------------------------------

    /// Returns the boolean value, if any.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Returns the numeric value, if any.
    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Returns the string value, if any.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// Returns the array contents, if any.
    #[must_use]
    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Returns the mutable array contents, if any.
    #[must_use]
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Returns the object contents, if any.
    #[must_use]
    pub fn as_object(&self) -> Option<&Vec<(String, Value)>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Returns the mutable object contents, if any.
    #[must_use]
    pub fn as_object_mut(&mut self) -> Option<&mut Vec<(String, Value)>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Returns the raw JSON string, if any.
    #[must_use]
    pub fn as_raw(&self) -> Option<&str> {
        match self {
            Value::Raw(s) => Some(s),
            _ => None,
        }
    }

    /// Returns the value at `index` in this array, if any.
    /// Returns `None` if not an array or if the index is out of bounds.
    #[must_use]
    pub fn get_index(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Array(a) => a.get(index),
            _ => None,
        }
    }

    /// Returns the number of elements in an array or object.
    /// Returns `0` for other types.
    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            _ => 0,
        }
    }

    /// Returns `true` if the array or object is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    // ------------------------------------------------------------------
    // Array helpers
    // ------------------------------------------------------------------

    /// Appends a value to this array value. Panics if not an array.
    pub fn push(&mut self, item: Value) {
        match self {
            Value::Array(a) => a.push(item),
            _ => panic!("push called on non-array value"),
        }
    }

    /// Inserts a value at the given index in this array, shifting later
    /// elements to the right. If `index` is out of bounds the item is
    /// appended. Panics if not an array.
    pub fn insert(&mut self, index: usize, item: Value) {
        match self {
            Value::Array(a) => {
                if index > a.len() {
                    a.push(item);
                } else {
                    a.insert(index, item);
                }
            }
            _ => panic!("insert called on non-array value"),
        }
    }

    /// Removes and returns the value at `index` from this array, if any.
    /// Panics if not an array.
    pub fn remove_index(&mut self, index: usize) -> Option<Value> {
        match self {
            Value::Array(a) => {
                if index < a.len() {
                    Some(a.remove(index))
                } else {
                    None
                }
            }
            _ => panic!("remove_index called on non-array value"),
        }
    }

    /// Replaces the value at `index` in this array with `replacement`,
    /// returning the old value if any. Panics if not an array.
    pub fn replace_index(&mut self, index: usize, replacement: Value) -> Option<Value> {
        match self {
            Value::Array(a) => {
                if index < a.len() {
                    Some(std::mem::replace(&mut a[index], replacement))
                } else {
                    None
                }
            }
            _ => panic!("replace_index called on non-array value"),
        }
    }

    // ------------------------------------------------------------------
    // Object helpers
    // ------------------------------------------------------------------

    /// Returns a reference to the object member with the given key.
    /// Keys are matched case-insensitively, as in cJSON.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.find_key(key, false).map(|idx| {
            let Value::Object(o) = self else { unreachable!() };
            &o[idx].1
        })
    }

    /// Returns a reference to the object member with the given key using
    /// case-sensitive matching.
    #[must_use]
    pub fn get_case_sensitive(&self, key: &str) -> Option<&Value> {
        self.find_key(key, true).map(|idx| {
            let Value::Object(o) = self else { unreachable!() };
            &o[idx].1
        })
    }

    /// Returns `true` if the object contains the given key.
    /// Keys are matched case-insensitively.
    #[must_use]
    pub fn has(&self, key: &str) -> bool {
        self.find_key(key, false).is_some()
    }

    /// Returns `true` if the object contains the given key using
    /// case-sensitive matching.
    #[must_use]
    pub fn has_case_sensitive(&self, key: &str) -> bool {
        self.find_key(key, true).is_some()
    }

    /// Adds a new member to this object. If the key already exists a new
    /// entry is still appended (cJSON semantics). Panics if not an object.
    pub fn add(&mut self, key: impl Into<String>, value: Value) {
        match self {
            Value::Object(o) => o.push((key.into(), value)),
            _ => panic!("add called on non-object value"),
        }
    }

    /// Removes the first member with the given key from this object and
    /// returns its value. Keys are matched case-insensitively.
    /// Panics if not an object.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        self.remove_impl(key, false)
    }

    /// Removes the first member with the given key using case-sensitive
    /// matching. Panics if not an object.
    pub fn remove_case_sensitive(&mut self, key: &str) -> Option<Value> {
        self.remove_impl(key, true)
    }

    /// Replaces the value of the first member with the given key. The key
    /// of the replacement item is set to `key`. Keys are matched
    /// case-insensitively. Returns the old value if any. Panics if not
    /// an object.
    pub fn replace(&mut self, key: &str, replacement: Value) -> Option<Value> {
        self.replace_impl(key, replacement, false)
    }

    /// Case-sensitive variant of [`Value::replace`].
    pub fn replace_case_sensitive(&mut self, key: &str, replacement: Value) -> Option<Value> {
        self.replace_impl(key, replacement, true)
    }

    // ------------------------------------------------------------------
    // Internal helpers
    // ------------------------------------------------------------------

    fn find_key(&self, key: &str, case_sensitive: bool) -> Option<usize> {
        let Value::Object(o) = self else {
            return None;
        };
        if case_sensitive {
            o.iter().position(|(k, _)| k == key)
        } else {
            o.iter()
                .position(|(k, _)| case_insensitive_eq(k.as_bytes(), key.as_bytes()))
        }
    }

    fn remove_impl(&mut self, key: &str, case_sensitive: bool) -> Option<Value> {
        let idx = self.find_key(key, case_sensitive)?;
        let Value::Object(o) = self else { unreachable!() };
        Some(o.remove(idx).1)
    }

    fn replace_impl(&mut self, key: &str, replacement: Value, case_sensitive: bool) -> Option<Value> {
        let idx = self.find_key(key, case_sensitive)?;
        let Value::Object(o) = self else { unreachable!() };
        let old = std::mem::replace(&mut o[idx].1, replacement);
        o[idx].0 = key.to_owned();
        Some(old)
    }

    // ------------------------------------------------------------------
    // Parsing / printing convenience
    // ------------------------------------------------------------------

    /// Parse a JSON string into a `Value`.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not valid JSON.
    pub fn parse(input: &str) -> Result<Value, Error> {
        parser::parse(input)
    }

    /// Parse a JSON string with options.
    ///
    /// # Errors
    ///
    /// Returns an error if the input is not valid JSON under the given options.
    pub fn parse_with_opts(input: &str, options: ParseOptions) -> Result<Value, Error> {
        parser::parse_with_opts(input, options)
    }

    /// Serialize this value to a formatted JSON string.
    #[must_use]
    pub fn print(&self) -> String {
        printer::print(self)
    }

    /// Serialize this value to a compact JSON string.
    #[must_use]
    pub fn print_unformatted(&self) -> String {
        printer::print_unformatted(self)
    }

    /// Recursively compares two values for equality.
    ///
    /// Object keys are matched case-insensitively when `case_sensitive` is
    /// `false`, matching cJSON's `cJSON_Compare` behavior.
    #[must_use]
    pub fn compare(&self, other: &Value, case_sensitive: bool) -> bool {
        compare_values(self, other, case_sensitive)
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.compare(other, true)
    }
}

/// Case-insensitive byte comparison. Two `NULL` pointers are not considered
/// equal in cJSON; here both empty slices compare equal, which is the natural
/// Rust equivalent.
fn case_insensitive_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter()
        .zip(b.iter())
        .all(|(x, y)| x.eq_ignore_ascii_case(y))
}

/// Compares two numbers using the same relative epsilon check as cJSON.
fn compare_double(a: f64, b: f64) -> bool {
    if a.is_nan() && b.is_nan() {
        return true;
    }
    if a.is_infinite() && b.is_infinite() {
        return a.signum() == b.signum();
    }
    let max_val = a.abs().max(b.abs());
    (a - b).abs() <= max_val * f64::EPSILON
}

fn compare_values(a: &Value, b: &Value, case_sensitive: bool) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => compare_double(*x, *y),
        (Value::String(x), Value::String(y)) | (Value::Raw(x), Value::Raw(y)) => x == y,
        (Value::Array(a_arr), Value::Array(b_arr)) => {
            a_arr.len() == b_arr.len()
                && a_arr
                    .iter()
                    .zip(b_arr.iter())
                    .all(|(x, y)| compare_values(x, y, case_sensitive))
        }
        (Value::Object(a_obj), Value::Object(b_obj)) => {
            // cJSON checks both directions to avoid subset matches.
            a_obj.iter().all(|(k, v)| {
                find_in_object(b_obj, k.as_bytes(), case_sensitive)
                    .map(|other_v| compare_values(v, other_v, case_sensitive))
                    .unwrap_or(false)
            }) && b_obj.iter().all(|(k, v)| {
                find_in_object(a_obj, k.as_bytes(), case_sensitive)
                    .map(|other_v| compare_values(v, other_v, case_sensitive))
                    .unwrap_or(false)
            })
        }
        _ => false,
    }
}

fn find_in_object<'a>(
    obj: &'a [(String, Value)],
    key: &[u8],
    case_sensitive: bool,
) -> Option<&'a Value> {
    if case_sensitive {
        obj.iter()
            .find(|(k, _)| k.as_bytes() == key)
            .map(|(_, v)| v)
    } else {
        obj.iter()
            .find(|(k, _)| case_insensitive_eq(k.as_bytes(), key))
            .map(|(_, v)| v)
    }
}

// ------------------------------------------------------------------
// Convenience helpers mirroring cJSON's AddXxxToObject helpers
// ------------------------------------------------------------------

/// Adds a `null` member to the given object. Panics if `object` is not an object.
pub fn add_null_to_object(object: &mut Value, name: impl Into<String>) -> Value {
    let value = Value::Null;
    object.add(name, value.clone());
    value
}

/// Adds a `true` member to the given object. Panics if `object` is not an object.
pub fn add_true_to_object(object: &mut Value, name: impl Into<String>) -> Value {
    let value = Value::Bool(true);
    object.add(name, value.clone());
    value
}

/// Adds a `false` member to the given object. Panics if `object` is not an object.
pub fn add_false_to_object(object: &mut Value, name: impl Into<String>) -> Value {
    let value = Value::Bool(false);
    object.add(name, value.clone());
    value
}

/// Adds a boolean member to the given object. Panics if `object` is not an object.
pub fn add_bool_to_object(object: &mut Value, name: impl Into<String>, boolean: bool) -> Value {
    let value = Value::Bool(boolean);
    object.add(name, value.clone());
    value
}

/// Adds a numeric member to the given object. Panics if `object` is not an object.
pub fn add_number_to_object(object: &mut Value, name: impl Into<String>, number: f64) -> Value {
    let value = Value::Number(number);
    object.add(name, value.clone());
    value
}

/// Adds a string member to the given object. Panics if `object` is not an object.
pub fn add_string_to_object(
    object: &mut Value,
    name: impl Into<String>,
    string: impl Into<String>,
) -> Value {
    let value = Value::String(string.into());
    object.add(name, value.clone());
    value
}

/// Adds a raw JSON member to the given object. Panics if `object` is not an object.
pub fn add_raw_to_object(object: &mut Value, name: impl Into<String>, raw: impl Into<String>) -> Value {
    let value = Value::Raw(raw.into());
    object.add(name, value.clone());
    value
}

/// Adds an object member to the given object and returns it. Panics if `object` is not an object.
pub fn add_object_to_object(object: &mut Value, name: impl Into<String>) -> Value {
    let value = Value::Object(Vec::new());
    object.add(name, value.clone());
    value
}

/// Adds an array member to the given object and returns it. Panics if `object` is not an object.
pub fn add_array_to_object(object: &mut Value, name: impl Into<String>) -> Value {
    let value = Value::Array(Vec::new());
    object.add(name, value.clone());
    value
}

/// Minify a JSON string by removing whitespace and C-style comments.
///
/// String literals are preserved, including whitespace and escaped quotes
/// inside them, matching cJSON's `cJSON_Minify` behavior.
#[must_use]
pub fn minify(json: &str) -> String {
    let mut output = String::with_capacity(json.len());
    let bytes = json.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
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
                    if i + 1 < bytes.len() {
                        i += 2;
                    }
                }
                _ => {
                    output.push('/');
                    i += 1;
                }
            },
            b'"' => {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
                output.push_str(&json[start..i]);
            }
            ch => {
                output.push(ch as char);
                i += 1;
            }
        }
    }

    output
}

// ------------------------------------------------------------------
// Tests
// ------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_and_predicates() {
        let v = Value::null();
        assert!(v.is_null());
        assert!(!v.is_bool());

        let v = Value::bool(true);
        assert!(v.is_true());
        assert!(v.is_bool());
        assert_eq!(v.as_bool(), Some(true));

        let v = Value::number(42.0);
        assert!(v.is_number());
        assert_eq!(v.as_f64(), Some(42.0));

        let v = Value::string("hello");
        assert!(v.is_string());
        assert_eq!(v.as_str(), Some("hello"));

        let v = Value::array();
        assert!(v.is_array());
        assert!(v.is_empty());

        let v = Value::object();
        assert!(v.is_object());
        assert!(v.is_empty());
    }

    #[test]
    fn object_case_insensitive_lookup() {
        let mut obj = Value::object();
        obj.add("Foo", Value::number(1.0));
        assert!(obj.has("foo"));
        assert!(obj.has_case_sensitive("Foo"));
        assert!(!obj.has_case_sensitive("foo"));
        assert_eq!(obj.get("foo").unwrap().as_f64(), Some(1.0));
    }

    #[test]
    fn compare() {
        let a = Value::array_of([Value::number(1.0), Value::string("x")]);
        let b = Value::array_of([Value::number(1.0), Value::string("x")]);
        assert!(a.compare(&b, true));

        let mut obj1 = Value::object();
        obj1.add("A", Value::number(1.0));
        let mut obj2 = Value::object();
        obj2.add("a", Value::number(1.0));
        assert!(obj1.compare(&obj2, false));
        assert!(!obj1.compare(&obj2, true));
    }

    #[test]
    fn helpers() {
        let mut obj = Value::object();
        add_null_to_object(&mut obj, "n");
        add_true_to_object(&mut obj, "t");
        add_false_to_object(&mut obj, "f");
        add_bool_to_object(&mut obj, "b", false);
        add_number_to_object(&mut obj, "num", 3.25);
        add_string_to_object(&mut obj, "s", "hi");
        add_raw_to_object(&mut obj, "r", "[1,2]");
        add_object_to_object(&mut obj, "o");
        add_array_to_object(&mut obj, "a");

        assert_eq!(obj.len(), 9);
        assert!(obj.get("n").unwrap().is_null());
        assert!(obj.get("t").unwrap().is_true());
        assert!(obj.get("f").unwrap().is_false());
        assert_eq!(obj.get("num").unwrap().as_f64(), Some(3.25));
    }
}
