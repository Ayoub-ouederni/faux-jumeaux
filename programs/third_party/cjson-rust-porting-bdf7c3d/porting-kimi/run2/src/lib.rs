//! A Rust port of the cJSON core library.
//!
//! This crate provides parsing, printing, and manipulation of JSON values
//! using an idiomatic, enum-based representation.

use std::fmt;

pub mod parser;
pub mod printer;

pub use parser::{parse, parse_with_opts};
pub use printer::{minify, print, print_unformatted};

/// The maximum nesting depth for arrays and objects.
pub const NESTING_LIMIT: usize = 1000;

/// Errors that can occur while parsing or manipulating JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The input ended unexpectedly.
    UnexpectedEnd,
    /// Invalid syntax at the given byte position.
    InvalidSyntax { position: usize, message: String },
    /// The input is nested too deeply.
    TooDeeplyNested,
    /// A number could not be parsed.
    InvalidNumber,
    /// An invalid Unicode escape sequence was encountered.
    InvalidUnicode,
    /// An invalid escape sequence was encountered.
    InvalidEscape,
    /// An invalid surrogate pair was encountered.
    InvalidSurrogatePair,
    /// A key was not a string where one was required.
    InvalidObjectKey,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::UnexpectedEnd => write!(f, "unexpected end of input"),
            Error::InvalidSyntax { position, message } => {
                write!(f, "invalid syntax at position {}: {}", position, message)
            }
            Error::TooDeeplyNested => write!(f, "input is too deeply nested"),
            Error::InvalidNumber => write!(f, "invalid number"),
            Error::InvalidUnicode => write!(f, "invalid unicode escape"),
            Error::InvalidEscape => write!(f, "invalid escape sequence"),
            Error::InvalidSurrogatePair => write!(f, "invalid surrogate pair"),
            Error::InvalidObjectKey => write!(f, "object key must be a string"),
        }
    }
}

impl std::error::Error for Error {}

/// A JSON value.
///
/// This enum is the Rust equivalent of cJSON's `cJSON` structure, but uses
/// strongly typed variants instead of a type integer and nullable fields.
#[derive(Debug, Clone)]
pub enum Value {
    /// The JSON `null` value.
    Null,
    /// A JSON boolean value.
    Bool(bool),
    /// A JSON number, stored as an `f64`.
    Number(f64),
    /// A JSON string.
    String(String),
    /// A JSON array of values.
    Array(Vec<Value>),
    /// A JSON object, represented as an ordered list of key/value pairs.
    Object(Vec<(String, Value)>),
    /// Raw JSON text. When printed, the contained text is emitted verbatim.
    Raw(String),
}

impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        self.compare(other, true)
    }
}

impl Value {
    /// Create a `Null` value.
    #[must_use]
    pub fn null() -> Self {
        Value::Null
    }

    /// Create a `Bool` value.
    #[must_use]
    pub fn bool(value: bool) -> Self {
        Value::Bool(value)
    }

    /// Create a `True` value.
    #[must_use]
    pub fn true_value() -> Self {
        Value::Bool(true)
    }

    /// Create a `False` value.
    #[must_use]
    pub fn false_value() -> Self {
        Value::Bool(false)
    }

    /// Create a `Number` value.
    #[must_use]
    pub fn number(value: f64) -> Self {
        Value::Number(value)
    }

    /// Create a `String` value.
    #[must_use]
    pub fn string(value: impl Into<String>) -> Self {
        Value::String(value.into())
    }

    /// Create an empty `Array` value.
    #[must_use]
    pub fn array() -> Self {
        Value::Array(Vec::new())
    }

    /// Create an `Array` value from a slice of values.
    #[must_use]
    pub fn array_from(values: impl Into<Vec<Value>>) -> Self {
        Value::Array(values.into())
    }

    /// Create an empty `Object` value.
    #[must_use]
    pub fn object() -> Self {
        Value::Object(Vec::new())
    }

    /// Create a `Raw` value.
    #[must_use]
    pub fn raw(value: impl Into<String>) -> Self {
        Value::Raw(value.into())
    }

    /// Returns `true` if the value is `Null`.
    #[must_use]
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Returns `true` if the value is a boolean.
    #[must_use]
    pub fn is_bool(&self) -> bool {
        matches!(self, Value::Bool(_))
    }

    /// Returns `true` if the value is the boolean `true`.
    #[must_use]
    pub fn is_true(&self) -> bool {
        matches!(self, Value::Bool(true))
    }

    /// Returns `true` if the value is the boolean `false`.
    #[must_use]
    pub fn is_false(&self) -> bool {
        matches!(self, Value::Bool(false))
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

    /// Returns `true` if the value is raw JSON.
    #[must_use]
    pub fn is_raw(&self) -> bool {
        matches!(self, Value::Raw(_))
    }

    /// Returns the boolean value if this value is a boolean.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Returns the number value if this value is a number.
    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Returns the number value as an `i32`, using saturation like cJSON.
    #[must_use]
    pub fn as_i32(&self) -> Option<i32> {
        self.as_f64().map(|n| n as i32)
    }

    /// Returns the string value if this value is a string or raw.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) | Value::Raw(s) => Some(s),
            _ => None,
        }
    }

    /// Returns the array contents if this value is an array.
    #[must_use]
    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Returns the mutable array contents if this value is an array.
    #[must_use]
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Returns the object contents if this value is an object.
    #[must_use]
    pub fn as_object(&self) -> Option<&Vec<(String, Value)>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Returns the mutable object contents if this value is an object.
    #[must_use]
    pub fn as_object_mut(&mut self) -> Option<&mut Vec<(String, Value)>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Returns the number of items in an array or object.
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

    /// Get an item from an array by index.
    #[must_use]
    pub fn get_array_item(&self, index: usize) -> Option<&Value> {
        self.as_array().and_then(|a| a.get(index))
    }

    /// Get a mutable item from an array by index.
    #[must_use]
    pub fn get_array_item_mut(&mut self, index: usize) -> Option<&mut Value> {
        self.as_array_mut().and_then(|a| a.get_mut(index))
    }

    /// Get an item from an object by key (case-insensitive).
    #[must_use]
    pub fn get_object_item(&self, key: &str) -> Option<&Value> {
        self.get_object_item_case(key, false)
    }

    /// Get an item from an object by key (case-sensitive).
    #[must_use]
    pub fn get_object_item_case_sensitive(&self, key: &str) -> Option<&Value> {
        self.get_object_item_case(key, true)
    }

    fn get_object_item_case(&self, key: &str, case_sensitive: bool) -> Option<&Value> {
        let object = self.as_object()?;
        object
            .iter()
            .find(|(k, _)| key_match(k, key, case_sensitive))
            .map(|(_, v)| v)
    }

    /// Get a mutable item from an object by key (case-insensitive).
    #[must_use]
    pub fn get_object_item_mut(&mut self, key: &str) -> Option<&mut Value> {
        let case_sensitive = false;
        let object = self.as_object_mut()?;
        object
            .iter_mut()
            .find(|(k, _)| key_match(k, key, case_sensitive))
            .map(|(_, v)| v)
    }

    /// Get a mutable item from an object by key (case-sensitive).
    #[must_use]
    pub fn get_object_item_case_sensitive_mut(&mut self, key: &str) -> Option<&mut Value> {
        let object = self.as_object_mut()?;
        object
            .iter_mut()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v)
    }

    /// Returns `true` if the object contains the given key (case-insensitive).
    #[must_use]
    pub fn has_object_item(&self, key: &str) -> bool {
        self.get_object_item(key).is_some()
    }

    /// Append an item to an array.
    ///
    /// Returns `true` on success, or `false` if this value is not an array.
    pub fn add_item_to_array(&mut self, item: Value) -> bool {
        match self {
            Value::Array(a) => {
                a.push(item);
                true
            }
            _ => false,
        }
    }

    /// Add a key/value pair to an object.
    ///
    /// Returns `true` on success, or `false` if this value is not an object.
    pub fn add_item_to_object(&mut self, key: impl Into<String>, item: Value) -> bool {
        match self {
            Value::Object(o) => {
                o.push((key.into(), item));
                true
            }
            _ => false,
        }
    }

    /// Insert an item into an array at the given index, shifting later items.
    ///
    /// If `index` is greater than the array length, the item is appended.
    /// Returns `true` on success, or `false` if this value is not an array.
    pub fn insert_item_in_array(&mut self, index: usize, item: Value) -> bool {
        match self {
            Value::Array(a) => {
                if index > a.len() {
                    a.push(item);
                } else {
                    a.insert(index, item);
                }
                true
            }
            _ => false,
        }
    }

    /// Remove and return an item from an array by index.
    #[must_use]
    pub fn detach_item_from_array(&mut self, index: usize) -> Option<Value> {
        self.as_array_mut().and_then(|a| {
            if index < a.len() {
                Some(a.remove(index))
            } else {
                None
            }
        })
    }

    /// Remove an item from an array by index.
    pub fn delete_item_from_array(&mut self, index: usize) -> bool {
        self.detach_item_from_array(index).is_some()
    }

    /// Remove and return an item from an object by key (case-insensitive).
    #[must_use]
    pub fn detach_item_from_object(&mut self, key: &str) -> Option<Value> {
        self.detach_item_from_object_case(key, false)
    }

    /// Remove and return an item from an object by key (case-sensitive).
    #[must_use]
    pub fn detach_item_from_object_case_sensitive(&mut self, key: &str) -> Option<Value> {
        self.detach_item_from_object_case(key, true)
    }

    fn detach_item_from_object_case(&mut self, key: &str, case_sensitive: bool) -> Option<Value> {
        let object = self.as_object_mut()?;
        let index = object
            .iter()
            .position(|(k, _)| key_match(k, key, case_sensitive))?;
        Some(object.remove(index).1)
    }

    /// Remove an item from an object by key (case-insensitive).
    pub fn delete_item_from_object(&mut self, key: &str) -> bool {
        self.detach_item_from_object(key).is_some()
    }

    /// Remove an item from an object by key (case-sensitive).
    pub fn delete_item_from_object_case_sensitive(&mut self, key: &str) -> bool {
        self.detach_item_from_object_case_sensitive(key).is_some()
    }

    /// Replace an item in an array by index.
    ///
    /// Returns the previous value on success, or `None` if the index is out of
    /// bounds or this value is not an array.
    pub fn replace_item_in_array(&mut self, index: usize, item: Value) -> Option<Value> {
        self.as_array_mut().and_then(|a| {
            if index < a.len() {
                Some(std::mem::replace(&mut a[index], item))
            } else {
                None
            }
        })
    }

    /// Replace an item in an object by key (case-insensitive).
    ///
    /// Returns the previous value on success, or `None` if the key is not found
    /// or this value is not an object.
    pub fn replace_item_in_object(&mut self, key: &str, item: Value) -> Option<Value> {
        self.replace_item_in_object_case(key, item, false)
    }

    /// Replace an item in an object by key (case-sensitive).
    pub fn replace_item_in_object_case_sensitive(&mut self, key: &str, item: Value) -> Option<Value> {
        self.replace_item_in_object_case(key, item, true)
    }

    fn replace_item_in_object_case(
        &mut self,
        key: &str,
        item: Value,
        case_sensitive: bool,
    ) -> Option<Value> {
        let object = self.as_object_mut()?;
        let index = object
            .iter()
            .position(|(k, _)| key_match(k, key, case_sensitive))?;
        Some(std::mem::replace(&mut object[index].1, item))
    }

    /// Add a `Null` value to an object.
    pub fn add_null_to_object(&mut self, key: impl Into<String>) -> bool {
        self.add_item_to_object(key, Value::Null)
    }

    /// Add a `Bool(true)` value to an object.
    pub fn add_true_to_object(&mut self, key: impl Into<String>) -> bool {
        self.add_item_to_object(key, Value::Bool(true))
    }

    /// Add a `Bool(false)` value to an object.
    pub fn add_false_to_object(&mut self, key: impl Into<String>) -> bool {
        self.add_item_to_object(key, Value::Bool(false))
    }

    /// Add a boolean value to an object.
    pub fn add_bool_to_object(&mut self, key: impl Into<String>, value: bool) -> bool {
        self.add_item_to_object(key, Value::Bool(value))
    }

    /// Add a number value to an object.
    pub fn add_number_to_object(&mut self, key: impl Into<String>, value: f64) -> bool {
        self.add_item_to_object(key, Value::Number(value))
    }

    /// Add a string value to an object.
    pub fn add_string_to_object(&mut self, key: impl Into<String>, value: impl Into<String>) -> bool {
        self.add_item_to_object(key, Value::String(value.into()))
    }

    /// Add a raw JSON value to an object.
    pub fn add_raw_to_object(&mut self, key: impl Into<String>, value: impl Into<String>) -> bool {
        self.add_item_to_object(key, Value::Raw(value.into()))
    }

    /// Add an empty object to an object.
    pub fn add_object_to_object(&mut self, key: impl Into<String>) -> bool {
        self.add_item_to_object(key, Value::Object(Vec::new()))
    }

    /// Add an empty array to an object.
    pub fn add_array_to_object(&mut self, key: impl Into<String>) -> bool {
        self.add_item_to_object(key, Value::Array(Vec::new()))
    }

    /// Create an array of numbers from a slice of `i32` values.
    #[must_use]
    pub fn int_array(numbers: &[i32]) -> Self {
        Value::Array(numbers.iter().map(|&n| Value::Number(f64::from(n))).collect())
    }

    /// Create an array of numbers from a slice of `f32` values.
    #[must_use]
    pub fn float_array(numbers: &[f32]) -> Self {
        Value::Array(numbers.iter().map(|&n| Value::Number(f64::from(n))).collect())
    }

    /// Create an array of numbers from a slice of `f64` values.
    #[must_use]
    pub fn double_array(numbers: &[f64]) -> Self {
        Value::Array(numbers.iter().copied().map(Value::Number).collect())
    }

    /// Create an array of strings from a slice of string slices.
    #[must_use]
    pub fn string_array(strings: &[&str]) -> Self {
        Value::Array(strings.iter().map(|&s| Value::String(s.to_owned())).collect())
    }

    /// Recursively compare two values for equality.
    ///
    /// If `case_sensitive` is `false`, object keys are compared case-insensitively.
    #[must_use]
    pub fn compare(&self, other: &Value, case_sensitive: bool) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => compare_double(*a, *b),
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Raw(a), Value::Raw(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|(x, y)| x.compare(y, case_sensitive))
            }
            (Value::Object(a), Value::Object(b)) => {
                if a.len() != b.len() {
                    return false;
                }
                a.iter().all(|(key, value)| {
                    b.iter()
                        .find(|(k, _)| key_match(k, key, case_sensitive))
                        .is_some_and(|(_, v)| value.compare(v, case_sensitive))
                }) && b.iter().all(|(key, value)| {
                    a.iter()
                        .find(|(k, _)| key_match(k, key, case_sensitive))
                        .is_some_and(|(_, v)| value.compare(v, case_sensitive))
                })
            }
            _ => false,
        }
    }
}

fn key_match(a: &str, b: &str, case_sensitive: bool) -> bool {
    if case_sensitive {
        a == b
    } else {
        a.eq_ignore_ascii_case(b)
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_and_type_checks() {
        assert!(Value::null().is_null());
        assert!(Value::true_value().is_true());
        assert!(Value::false_value().is_false());
        assert!(Value::bool(true).is_bool());
        assert!(Value::number(42.0).is_number());
        assert!(Value::string("hello").is_string());
        assert!(Value::array().is_array());
        assert!(Value::object().is_object());
        assert!(Value::raw("{}").is_raw());
    }

    #[test]
    fn getters() {
        assert_eq!(Value::bool(true).as_bool(), Some(true));
        assert_eq!(Value::number(2.5).as_f64(), Some(2.5));
        assert_eq!(Value::number(3.9).as_i32(), Some(3));
        assert_eq!(Value::string("x").as_str(), Some("x"));
        assert_eq!(Value::array().as_array(), Some(&Vec::new()));
        assert_eq!(Value::object().as_object(), Some(&Vec::new()))
    }

    #[test]
    fn array_manipulation() {
        let mut arr = Value::array();
        arr.add_item_to_array(Value::number(1.0));
        arr.add_item_to_array(Value::number(2.0));
        assert_eq!(arr.len(), 2);
        assert_eq!(arr.get_array_item(0).unwrap().as_f64(), Some(1.0));

        arr.insert_item_in_array(0, Value::number(0.0));
        assert_eq!(arr.get_array_item(0).unwrap().as_f64(), Some(0.0));

        let removed = arr.detach_item_from_array(1);
        assert_eq!(removed.unwrap().as_f64(), Some(1.0));

        let old = arr.replace_item_in_array(0, Value::number(9.0));
        assert_eq!(old.unwrap().as_f64(), Some(0.0));
    }

    #[test]
    fn object_manipulation() {
        let mut obj = Value::object();
        obj.add_string_to_object("name", "Alice");
        obj.add_number_to_object("age", 30.0);

        assert!(obj.has_object_item("name"));
        assert!(obj.has_object_item("NAME")); // case-insensitive
        assert!(!obj.has_object_item("missing"));

        assert_eq!(
            obj.get_object_item_case_sensitive("name")
                .unwrap()
                .as_str(),
            Some("Alice")
        );

        let removed = obj.detach_item_from_object("age");
        assert_eq!(removed.unwrap().as_f64(), Some(30.0));

        let old = obj.replace_item_in_object("name", Value::string("Bob".to_owned()));
        assert_eq!(old.unwrap().as_str(), Some("Alice"));
    }

    #[test]
    fn compare_values() {
        let a = Value::array_from(vec![Value::number(1.0), Value::string("x")]);
        let b = Value::array_from(vec![Value::number(1.0), Value::string("x")]);
        assert!(a.compare(&b, true));

        let mut obj1 = Value::object();
        obj1.add_string_to_object("A", "b");
        let mut obj2 = Value::object();
        obj2.add_string_to_object("a", "b");
        assert!(obj1.compare(&obj2, false));
        assert!(!obj1.compare(&obj2, true));
    }
}
