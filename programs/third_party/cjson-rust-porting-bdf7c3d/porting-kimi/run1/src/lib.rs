//! Idiomatic Rust port of the cJSON core library.
//!
//! This crate provides parsing, printing, and manipulation of JSON values using
//! a strongly typed [`Value`] enum instead of the untagged C struct.

pub mod parser;
pub mod printer;

use std::fmt;

pub use parser::parse;
pub use printer::{print, print_unformatted};

/// Maximum nesting depth for arrays and objects.
pub const NESTING_LIMIT: usize = 1000;

/// A JSON number, modeled after cJSON's `valuedouble` / `valueint` pair.
#[derive(Debug, Clone, Copy)]
pub struct Number {
    value: f64,
    int_value: i32,
}

impl Number {
    /// Create a new JSON number from an `f64`.
    pub fn new(value: f64) -> Self {
        let int_value = if value >= i32::MAX as f64 {
            i32::MAX
        } else if value <= i32::MIN as f64 {
            i32::MIN
        } else {
            value as i32
        };
        Self { value, int_value }
    }

    /// Return the raw `f64` value.
    pub fn as_f64(&self) -> f64 {
        self.value
    }

    /// Return the saturated `i32` value, matching cJSON semantics.
    pub fn as_i32(&self) -> i32 {
        self.int_value
    }

    /// Return `true` if the number is an integral value in the `i32` range.
    pub fn is_integer(&self) -> bool {
        self.value == f64::from(self.int_value)
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl Eq for Number {}

impl From<f64> for Number {
    fn from(value: f64) -> Self {
        Self::new(value)
    }
}

impl From<i32> for Number {
    fn from(value: i32) -> Self {
        Self::new(f64::from(value))
    }
}

/// A JSON value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// The JSON `null` literal.
    Null,
    /// A JSON boolean.
    Bool(bool),
    /// A JSON number.
    Number(Number),
    /// A JSON string.
    String(String),
    /// A JSON array.
    Array(Vec<Value>),
    /// A JSON object. Items are stored in insertion order.
    Object(Vec<(String, Value)>),
    /// Raw JSON text that is printed verbatim.
    Raw(String),
}

/// Errors that can occur when working with JSON values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// A parsing error, including the byte position where it occurred.
    Parse { position: usize, message: String },
    /// A type or operation error.
    Type { message: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Parse { position, message } => {
                write!(f, "parse error at position {position}: {message}")
            }
            Error::Type { message } => write!(f, "type error: {message}"),
        }
    }
}

impl std::error::Error for Error {}

impl Value {
    // ------------------------------------------------------------------
    // Constructors
    // ------------------------------------------------------------------

    /// Create a `null` value.
    pub fn null() -> Self {
        Self::Null
    }

    /// Create a boolean value.
    pub fn bool(value: bool) -> Self {
        Self::Bool(value)
    }

    /// Create a number value from an `f64`.
    pub fn number(value: f64) -> Self {
        Self::Number(Number::new(value))
    }

    /// Create a string value.
    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    /// Create an array value.
    pub fn array() -> Self {
        Self::Array(Vec::new())
    }

    /// Create an array value containing the provided items.
    pub fn array_with(items: impl IntoIterator<Item = Value>) -> Self {
        Self::Array(items.into_iter().collect())
    }

    /// Create an object value.
    pub fn object() -> Self {
        Self::Object(Vec::new())
    }

    /// Create an object value containing the provided key/value pairs.
    pub fn object_with(items: impl IntoIterator<Item = (String, Value)>) -> Self {
        Self::Object(items.into_iter().collect())
    }

    /// Create a raw JSON value.
    ///
    /// The provided string is inserted into the serialized output verbatim,
    /// without any quoting or escaping.
    pub fn raw(value: impl Into<String>) -> Self {
        Self::Raw(value.into())
    }

    // ------------------------------------------------------------------
    // Type checks
    // ------------------------------------------------------------------

    /// Return `true` if the value is `null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Return `true` if the value is a boolean.
    pub fn is_bool(&self) -> bool {
        matches!(self, Self::Bool(_))
    }

    /// Return `true` if the value is the boolean `true`.
    pub fn is_true(&self) -> bool {
        matches!(self, Self::Bool(true))
    }

    /// Return `true` if the value is the boolean `false`.
    pub fn is_false(&self) -> bool {
        matches!(self, Self::Bool(false))
    }

    /// Return `true` if the value is a number.
    pub fn is_number(&self) -> bool {
        matches!(self, Self::Number(_))
    }

    /// Return `true` if the value is a string.
    pub fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }

    /// Return `true` if the value is an array.
    pub fn is_array(&self) -> bool {
        matches!(self, Self::Array(_))
    }

    /// Return `true` if the value is an object.
    pub fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }

    /// Return `true` if the value is raw JSON.
    pub fn is_raw(&self) -> bool {
        matches!(self, Self::Raw(_))
    }

    // ------------------------------------------------------------------
    // Value extraction
    // ------------------------------------------------------------------

    /// Get the boolean value, if any.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Get the number value, if any.
    pub fn as_number(&self) -> Option<Number> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Get the `f64` value, if any.
    pub fn as_f64(&self) -> Option<f64> {
        self.as_number().map(|n| n.as_f64())
    }

    /// Get the `i32` value, if any.
    pub fn as_i32(&self) -> Option<i32> {
        self.as_number().map(|n| n.as_i32())
    }

    /// Get the string value, if any.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s),
            _ => None,
        }
    }

    /// Get the array contents, if any.
    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Self::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Get the mutable array contents, if any.
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Self::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Get the object contents, if any.
    pub fn as_object(&self) -> Option<&Vec<(String, Value)>> {
        match self {
            Self::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Get the mutable object contents, if any.
    pub fn as_object_mut(&mut self) -> Option<&mut Vec<(String, Value)>> {
        match self {
            Self::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Get the raw string, if any.
    pub fn as_raw(&self) -> Option<&str> {
        match self {
            Self::Raw(s) => Some(s),
            _ => None,
        }
    }

    // ------------------------------------------------------------------
    // Tree query
    // ------------------------------------------------------------------

    /// Return the number of items in an array or object.
    pub fn len(&self) -> usize {
        match self {
            Self::Array(a) => a.len(),
            Self::Object(o) => o.len(),
            _ => 0,
        }
    }

    /// Return `true` if the array or object is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Get an array item by index.
    pub fn get_array_item(&self, index: usize) -> Option<&Value> {
        self.as_array()?.get(index)
    }

    /// Get a mutable array item by index.
    pub fn get_array_item_mut(&mut self, index: usize) -> Option<&mut Value> {
        self.as_array_mut()?.get_mut(index)
    }

    /// Get an object item by key, case insensitive.
    pub fn get_object_item(&self, key: &str) -> Option<&Value> {
        let obj = self.as_object()?;
        for (k, v) in obj {
            if k.eq_ignore_ascii_case(key) {
                return Some(v);
            }
        }
        None
    }

    /// Get an object item by key, case sensitive.
    pub fn get_object_item_case_sensitive(&self, key: &str) -> Option<&Value> {
        let obj = self.as_object()?;
        for (k, v) in obj {
            if k == key {
                return Some(v);
            }
        }
        None
    }

    /// Return `true` if the object contains the given key (case insensitive).
    pub fn has_object_item(&self, key: &str) -> bool {
        self.get_object_item(key).is_some()
    }

    /// Get an item using a path-like accessor. Objects are queried by key
    /// (case sensitive) and arrays by `usize` index.
    pub fn get(&self, key: &str) -> Option<&Value> {
        if let Ok(index) = key.parse::<usize>() && let Some(v) = self.get_array_item(index) {
            return Some(v);
        }
        self.get_object_item_case_sensitive(key)
    }

    // ------------------------------------------------------------------
    // Tree mutation
    // ------------------------------------------------------------------

    /// Append an item to an array.
    pub fn add_item_to_array(&mut self, item: Value) -> Result<(), Error> {
        match self {
            Self::Array(a) => {
                a.push(item);
                Ok(())
            }
            _ => Err(Error::Type {
                message: "value is not an array".to_string(),
            }),
        }
    }

    /// Add a key/value pair to an object.
    pub fn add_item_to_object(&mut self, key: impl Into<String>, item: Value) -> Result<(), Error> {
        match self {
            Self::Object(o) => {
                o.push((key.into(), item));
                Ok(())
            }
            _ => Err(Error::Type {
                message: "value is not an object".to_string(),
            }),
        }
    }

    /// Convenience helper: add a `null` value to an object.
    pub fn add_null_to_object(&mut self, key: impl Into<String>) -> Result<(), Error> {
        self.add_item_to_object(key, Self::Null)
    }

    /// Convenience helper: add a boolean value to an object.
    pub fn add_bool_to_object(&mut self, key: impl Into<String>, value: bool) -> Result<(), Error> {
        self.add_item_to_object(key, Self::Bool(value))
    }

    /// Convenience helper: add a number value to an object.
    pub fn add_number_to_object(&mut self, key: impl Into<String>, value: f64) -> Result<(), Error> {
        self.add_item_to_object(key, Self::Number(Number::new(value)))
    }

    /// Convenience helper: add a string value to an object.
    pub fn add_string_to_object(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), Error> {
        self.add_item_to_object(key, Self::String(value.into()))
    }

    /// Convenience helper: add a raw JSON value to an object.
    pub fn add_raw_to_object(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), Error> {
        self.add_item_to_object(key, Self::Raw(value.into()))
    }

    /// Convenience helper: add an empty object to an object.
    pub fn add_object_to_object(&mut self, key: impl Into<String>) -> Result<(), Error> {
        self.add_item_to_object(key, Self::Object(Vec::new()))
    }

    /// Convenience helper: add an empty array to an object.
    pub fn add_array_to_object(&mut self, key: impl Into<String>) -> Result<(), Error> {
        self.add_item_to_object(key, Self::Array(Vec::new()))
    }

    /// Detach and return the array item at `index`, if it exists.
    pub fn detach_item_from_array(&mut self, index: usize) -> Option<Value> {
        let a = self.as_array_mut()?;
        if index < a.len() {
            Some(a.remove(index))
        } else {
            None
        }
    }

    /// Remove the array item at `index`, if it exists.
    pub fn delete_item_from_array(&mut self, index: usize) -> bool {
        self.detach_item_from_array(index).is_some()
    }

    /// Detach and return the object item with the given key (case insensitive).
    pub fn detach_item_from_object(&mut self, key: &str) -> Option<Value> {
        let o = self.as_object_mut()?;
        let pos = o.iter().position(|(k, _)| k.eq_ignore_ascii_case(key))?;
        Some(o.remove(pos).1)
    }

    /// Detach and return the object item with the given key (case sensitive).
    pub fn detach_item_from_object_case_sensitive(&mut self, key: &str) -> Option<Value> {
        let o = self.as_object_mut()?;
        let pos = o.iter().position(|(k, _)| k == key)?;
        Some(o.remove(pos).1)
    }

    /// Remove the object item with the given key (case insensitive).
    pub fn delete_item_from_object(&mut self, key: &str) -> bool {
        self.detach_item_from_object(key).is_some()
    }

    /// Remove the object item with the given key (case sensitive).
    pub fn delete_item_from_object_case_sensitive(&mut self, key: &str) -> bool {
        self.detach_item_from_object_case_sensitive(key).is_some()
    }

    /// Insert an item into an array at `index`. Items at and after `index`
    /// are shifted to the right. If `index` is out of bounds, the item is
    /// appended.
    pub fn insert_item_in_array(&mut self, index: usize, item: Value) -> Result<(), Error> {
        match self {
            Self::Array(a) => {
                if index > a.len() {
                    a.push(item);
                } else {
                    a.insert(index, item);
                }
                Ok(())
            }
            _ => Err(Error::Type {
                message: "value is not an array".to_string(),
            }),
        }
    }

    /// Replace the array item at `index` with `replacement`.
    pub fn replace_item_in_array(
        &mut self,
        index: usize,
        replacement: Value,
    ) -> Result<Value, Error> {
        match self {
            Self::Array(a) => {
                if index >= a.len() {
                    return Err(Error::Type {
                        message: "array index out of bounds".to_string(),
                    });
                }
                Ok(std::mem::replace(&mut a[index], replacement))
            }
            _ => Err(Error::Type {
                message: "value is not an array".to_string(),
            }),
        }
    }

    /// Replace the object item identified by `key` (case sensitive) with
    /// `replacement`, preserving the original key's casing.
    pub fn replace_item_in_object(
        &mut self,
        key: &str,
        replacement: Value,
    ) -> Result<Value, Error> {
        match self {
            Self::Object(o) => {
                if let Some(pos) = o.iter().position(|(k, _)| k == key) {
                    let old = std::mem::replace(&mut o[pos].1, replacement);
                    Ok(old)
                } else {
                    Err(Error::Type {
                        message: format!("object has no key '{key}'"),
                    })
                }
            }
            _ => Err(Error::Type {
                message: "value is not an object".to_string(),
            }),
        }
    }

    /// Replace the object item identified by `key` (case insensitive) with
    /// `replacement`, preserving the original key's casing.
    pub fn replace_item_in_object_case_insensitive(
        &mut self,
        key: &str,
        replacement: Value,
    ) -> Result<Value, Error> {
        match self {
            Self::Object(o) => {
                if let Some(pos) = o.iter().position(|(k, _)| k.eq_ignore_ascii_case(key)) {
                    let old = std::mem::replace(&mut o[pos].1, replacement);
                    Ok(old)
                } else {
                    Err(Error::Type {
                        message: format!("object has no key '{key}'"),
                    })
                }
            }
            _ => Err(Error::Type {
                message: "value is not an object".to_string(),
            }),
        }
    }

    // ------------------------------------------------------------------
    // Bulk constructors
    // ------------------------------------------------------------------

    /// Create an array of numbers from an `&[i32]` slice.
    pub fn int_array(numbers: &[i32]) -> Self {
        Self::array_with(numbers.iter().copied().map(|n| Self::Number(Number::new(f64::from(n)))))
    }

    /// Create an array of numbers from an `&[f32]` slice.
    pub fn float_array(numbers: &[f32]) -> Self {
        Self::array_with(numbers.iter().map(|&n| Self::Number(Number::new(f64::from(n)))))
    }

    /// Create an array of numbers from an `&[f64]` slice.
    pub fn double_array(numbers: &[f64]) -> Self {
        Self::array_with(numbers.iter().map(|&n| Self::Number(Number::new(n))))
    }

    /// Create an array of strings from a slice of string-like values.
    pub fn string_array(strings: &[impl AsRef<str>]) -> Self {
        Self::array_with(strings.iter().map(|s| Self::String(s.as_ref().to_string())))
    }

    // ------------------------------------------------------------------
    // Duplication and comparison
    // ------------------------------------------------------------------

    /// Create a deep copy of the value.
    pub fn duplicate(&self) -> Self {
        self.clone()
    }

    /// Recursively compare two values for equality, matching cJSON semantics.
    ///
    /// Object keys are compared case sensitively when `case_sensitive` is
    /// `true`, otherwise case insensitively. Numbers are compared using a
    /// relative epsilon tolerance.
    pub fn compare(&self, other: &Self, case_sensitive: bool) -> bool {
        compare_values(self, other, case_sensitive)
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
                && a.iter().zip(b.iter()).all(|(x, y)| compare_values(x, y, case_sensitive))
        }
        (Value::Object(a), Value::Object(b)) => {
            if a.len() != b.len() {
                return false;
            }
            a.iter().all(|(key, val)| {
                let found = if case_sensitive {
                    b.iter().find(|(k, _)| k == key)
                } else {
                    b.iter().find(|(k, _)| k.eq_ignore_ascii_case(key))
                };
                found.is_some_and(|(_, v)| compare_values(val, v, case_sensitive))
            })
        }
        _ => false,
    }
}

fn compare_double(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let max_val = a.abs().max(b.abs());
    (a - b).abs() <= max_val * f64::EPSILON
}

/// Remove whitespace and C-style comments from a JSON string.
///
/// This is a safe functional equivalent of `cJSON_Minify`.
pub fn minify(json: &str) -> String {
    let mut result = String::with_capacity(json.len());
    let mut chars = json.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' | '\r' | '\n' => {}
            '/' => {
                if chars.peek() == Some(&'/') {
                    chars.next();
                    for c in chars.by_ref() {
                        if c == '\n' {
                            break;
                        }
                    }
                } else if chars.peek() == Some(&'*') {
                    chars.next();
                    let mut prev = '\0';
                    for c in chars.by_ref() {
                        if prev == '*' && c == '/' {
                            break;
                        }
                        prev = c;
                    }
                } else {
                    result.push('/');
                }
            }
            '"' => {
                result.push('"');
                while let Some(c) = chars.next() {
                    result.push(c);
                    if c == '\\' {
                        if let Some(next) = chars.next() {
                            result.push(next);
                        }
                    } else if c == '"' {
                        break;
                    }
                }
            }
            other => result.push(other),
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_and_type_checks() {
        assert!(Value::null().is_null());
        assert!(Value::bool(true).is_true());
        assert!(Value::bool(false).is_false());
        assert!(Value::number(42.0).is_number());
        assert!(Value::string("hi").is_string());
        assert!(Value::array().is_array());
        assert!(Value::object().is_object());
        assert!(Value::raw("{}").is_raw());
    }

    #[test]
    fn object_query_and_mutation() {
        let mut obj = Value::object();
        obj.add_string_to_object("name", "Alice").unwrap();
        obj.add_number_to_object("age", 30.0).unwrap();
        assert_eq!(obj.len(), 2);
        assert_eq!(obj.get_object_item("NAME").and_then(|v| v.as_str()), Some("Alice"));
        assert_eq!(obj.get_object_item_case_sensitive("age").and_then(|v| v.as_f64()), Some(30.0));

        obj.delete_item_from_object("AGE");
        assert_eq!(obj.len(), 1);
    }

    #[test]
    fn array_mutation() {
        let mut arr = Value::array();
        arr.add_item_to_array(Value::number(1.0)).unwrap();
        arr.add_item_to_array(Value::number(2.0)).unwrap();
        arr.insert_item_in_array(1, Value::number(1.5)).unwrap();
        assert_eq!(arr.len(), 3);
        assert_eq!(arr.get_array_item(1).and_then(|v| v.as_f64()), Some(1.5));

        let old = arr.replace_item_in_array(0, Value::number(10.0)).unwrap();
        assert_eq!(old.as_f64(), Some(1.0));
        assert_eq!(arr.get_array_item(0).and_then(|v| v.as_f64()), Some(10.0));
    }

    #[test]
    fn compare_matches_cjson_semantics() {
        let a = parse(r#"{"a":1,"b":[true,null]}"#).unwrap();
        let b = parse(r#"{"b":[true,null],"a":1}"#).unwrap();
        assert!(a.compare(&b, true));

        let c = parse(r#"{"A":1}"#).unwrap();
        let d = parse(r#"{"a":1}"#).unwrap();
        assert!(c.compare(&d, false));
        assert!(!c.compare(&d, true));
    }

    #[test]
    fn minify_strips_comments_and_whitespace() {
        let input = r#"{ "a": 1 /* comment */ , "b": 2 } // end"#;
        assert_eq!(minify(input), r#"{"a":1,"b":2}"#);
    }
}
