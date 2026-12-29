//! A Rust port of the cJSON core library.
//!
//! This crate provides parsing, printing, and manipulation of JSON values
//! with an idiomatic, safe Rust API. It aims to be functionally equivalent
//! to the original cJSON library (`cJSON.c` / `cJSON.h`).

pub mod parser;
pub mod printer;

pub use parser::{parse, parse_with_opts, Error, ParseOptions};
pub use printer::{minify, print, print_unformatted};

use std::f64;
use std::fmt;
use std::ops::{Index, IndexMut};

/// Maximum nesting depth for arrays and objects when parsing.
/// Matches cJSON's `CJSON_NESTING_LIMIT`.
pub const NESTING_LIMIT: usize = 1000;

/// Represents a JSON value.
#[derive(Debug, Clone, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
    /// Raw JSON text that is inserted verbatim when printed.
    Raw(String),
}

/// A JSON number, stored as `f64` with an optional saturated `i32` view.
#[derive(Debug, Clone, Copy)]
pub struct Number {
    value: f64,
}

impl Number {
    /// Create a new JSON number.
    #[must_use]
    pub fn new(value: f64) -> Self {
        Self { value }
    }

    /// Return the number as `f64`.
    #[must_use]
    pub fn as_f64(self) -> f64 {
        self.value
    }

    /// Return the number saturated to an `i32`.
    /// Matches cJSON's `valueint` semantics.
    #[must_use]
    pub fn as_i32(self) -> i32 {
        let value = self.value;
        if value >= f64::from(i32::MAX) {
            i32::MAX
        } else if value <= f64::from(i32::MIN) {
            i32::MIN
        } else {
            value as i32
        }
    }
}

impl PartialEq for Number {
    /// Compare two numbers using cJSON's relative epsilon comparison.
    fn eq(&self, other: &Self) -> bool {
        compare_double(self.value, other.value)
    }
}

impl Eq for Number {}

impl PartialEq for Value {
    /// Recursively compare two JSON values.
    ///
    /// Numbers are compared with cJSON's relative epsilon comparison.
    /// Object keys are matched case sensitively.
    fn eq(&self, other: &Self) -> bool {
        self.compare(other, true)
    }
}

impl Value {
    /// Recursively compare two values with optional case sensitive object keys.
    #[must_use]
    pub fn compare(&self, other: &Self, case_sensitive: bool) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Raw(a), Value::Raw(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => {
                if a.len() != b.len() {
                    return false;
                }
                a.iter().zip(b.iter()).all(|(x, y)| x.compare(y, case_sensitive))
            }
            (Value::Object(a), Value::Object(b)) => {
                if a.len() != b.len() {
                    return false;
                }
                a.iter().all(|(key, value)| {
                    match find_object_item(b, key, case_sensitive) {
                        Some(other_value) => value.compare(other_value, case_sensitive),
                        None => false,
                    }
                })
            }
            _ => false,
        }
    }

    // ------------------------------------------------------------------
    // Type predicates
    // ------------------------------------------------------------------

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

    /// Returns `true` if the value is `true`.
    #[must_use]
    pub fn is_true(&self) -> bool {
        matches!(self, Value::Bool(true))
    }

    /// Returns `true` if the value is `false`.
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

    /// Returns the number value, if any.
    #[must_use]
    pub fn as_number(&self) -> Option<Number> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Returns the number value as `f64`, if any.
    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        self.as_number().map(Number::as_f64)
    }

    /// Returns the number value as a saturated `i32`, if any.
    #[must_use]
    pub fn as_i32(&self) -> Option<i32> {
        self.as_number().map(Number::as_i32)
    }

    /// Returns the string value, if any.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// Returns the array value, if any.
    #[must_use]
    pub fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Returns a mutable reference to the array value, if any.
    #[must_use]
    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Value>> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Returns the object value, if any.
    #[must_use]
    pub fn as_object(&self) -> Option<&Vec<(String, Value)>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Returns a mutable reference to the object value, if any.
    #[must_use]
    pub fn as_object_mut(&mut self) -> Option<&mut Vec<(String, Value)>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Returns the raw string value, if any.
    #[must_use]
    pub fn as_raw(&self) -> Option<&str> {
        match self {
            Value::Raw(s) => Some(s),
            _ => None,
        }
    }

    // ------------------------------------------------------------------
    // Constructors
    // ------------------------------------------------------------------

    /// Create a `Null` value.
    #[must_use]
    pub fn null() -> Self {
        Value::Null
    }

    /// Create a `true` value.
    #[must_use]
    pub fn true_value() -> Self {
        Value::Bool(true)
    }

    /// Create a `false` value.
    #[must_use]
    pub fn false_value() -> Self {
        Value::Bool(false)
    }

    /// Create a boolean value.
    #[must_use]
    pub fn bool(value: bool) -> Self {
        Value::Bool(value)
    }

    /// Create a number value.
    #[must_use]
    pub fn number(value: f64) -> Self {
        Value::Number(Number::new(value))
    }

    /// Create a string value.
    #[must_use]
    pub fn string<S: Into<String>>(value: S) -> Self {
        Value::String(value.into())
    }

    /// Create a raw JSON value.
    #[must_use]
    pub fn raw<S: Into<String>>(value: S) -> Self {
        Value::Raw(value.into())
    }

    /// Create an empty array value.
    #[must_use]
    pub fn array() -> Self {
        Value::Array(Vec::new())
    }

    /// Create an array value from an iterator of values.
    #[must_use]
    pub fn array_with(values: impl IntoIterator<Item = Value>) -> Self {
        Value::Array(values.into_iter().collect())
    }

    /// Create an array of integers.
    #[must_use]
    pub fn int_array(values: &[i32]) -> Self {
        Value::Array(values.iter().map(|&n| Value::Number(Number::new(f64::from(n)))).collect())
    }

    /// Create an array of `f32` values.
    #[must_use]
    pub fn float_array(values: &[f32]) -> Self {
        Value::Array(values.iter().map(|&n| Value::Number(Number::new(f64::from(n)))).collect())
    }

    /// Create an array of `f64` values.
    #[must_use]
    pub fn double_array(values: &[f64]) -> Self {
        Value::Array(values.iter().map(|&n| Value::Number(Number::new(n))).collect())
    }

    /// Create an array of strings.
    #[must_use]
    pub fn string_array(values: &[String]) -> Self {
        Value::Array(values.iter().cloned().map(Value::String).collect())
    }

    /// Create an empty object value.
    #[must_use]
    pub fn object() -> Self {
        Value::Object(Vec::new())
    }

    /// Create an object value from an iterator of key-value pairs.
    #[must_use]
    pub fn object_with(values: impl IntoIterator<Item = (String, Value)>) -> Self {
        Value::Object(values.into_iter().collect())
    }

    // ------------------------------------------------------------------
    // Array helpers
    // ------------------------------------------------------------------

    /// Returns the number of items in an array (or object).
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

    /// Returns the array item at `index`, if any.
    #[must_use]
    pub fn get_array_item(&self, index: usize) -> Option<&Value> {
        match self {
            Value::Array(a) => a.get(index),
            _ => None,
        }
    }

    /// Returns a mutable reference to the array item at `index`, if any.
    #[must_use]
    pub fn get_array_item_mut(&mut self, index: usize) -> Option<&mut Value> {
        match self {
            Value::Array(a) => a.get_mut(index),
            _ => None,
        }
    }

    /// Append `item` to the array.
    ///
    /// Returns `true` on success. Returns `false` if the value is not an array.
    pub fn add_item_to_array(&mut self, item: Value) -> bool {
        match self {
            Value::Array(a) => {
                a.push(item);
                true
            }
            _ => false,
        }
    }

    /// Detach the array item at `index` and return it.
    #[must_use]
    pub fn detach_item_from_array(&mut self, index: usize) -> Option<Value> {
        match self {
            Value::Array(a) if index < a.len() => Some(a.remove(index)),
            _ => None,
        }
    }

    /// Remove the array item at `index`.
    pub fn delete_item_from_array(&mut self, index: usize) -> bool {
        self.detach_item_from_array(index).is_some()
    }

    /// Insert `item` at `index`, shifting existing items to the right.
    /// If `index` is out of bounds, the item is appended.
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

    /// Replace the array item at `index` with `item`.
    pub fn replace_item_in_array(&mut self, index: usize, item: Value) -> bool {
        match self {
            Value::Array(a) if index < a.len() => {
                a[index] = item;
                true
            }
            _ => false,
        }
    }

    // ------------------------------------------------------------------
    // Object helpers
    // ------------------------------------------------------------------

    /// Returns the object item with the given key (case insensitive).
    #[must_use]
    pub fn get_object_item(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(o) => find_object_item(o, key, false),
            _ => None,
        }
    }

    /// Returns the object item with the given key (case sensitive).
    #[must_use]
    pub fn get_object_item_case_sensitive(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(o) => find_object_item(o, key, true),
            _ => None,
        }
    }

    /// Returns a mutable reference to the object item with the given key (case insensitive).
    #[must_use]
    pub fn get_object_item_mut(&mut self, key: &str) -> Option<&mut Value> {
        match self {
            Value::Object(o) => find_object_item_mut(o, key, false),
            _ => None,
        }
    }

    /// Returns a mutable reference to the object item with the given key (case sensitive).
    #[must_use]
    pub fn get_object_item_case_sensitive_mut(&mut self, key: &str) -> Option<&mut Value> {
        match self {
            Value::Object(o) => find_object_item_mut(o, key, true),
            _ => None,
        }
    }

    /// Returns `true` if the object contains the given key (case insensitive).
    #[must_use]
    pub fn has_object_item(&self, key: &str) -> bool {
        self.get_object_item(key).is_some()
    }

    /// Add `item` to the object with the given key.
    pub fn add_item_to_object<S: Into<String>>(&mut self, key: S, item: Value) -> bool {
        match self {
            Value::Object(o) => {
                o.push((key.into(), item));
                true
            }
            _ => false,
        }
    }

    /// Detach the object item with the given key (case insensitive) and return it.
    #[must_use]
    pub fn detach_item_from_object(&mut self, key: &str) -> Option<Value> {
        match self {
            Value::Object(o) => {
                let index = find_object_item_index(o, key, false)?;
                Some(o.remove(index).1)
            }
            _ => None,
        }
    }

    /// Detach the object item with the given key (case sensitive) and return it.
    #[must_use]
    pub fn detach_item_from_object_case_sensitive(&mut self, key: &str) -> Option<Value> {
        match self {
            Value::Object(o) => {
                let index = find_object_item_index(o, key, true)?;
                Some(o.remove(index).1)
            }
            _ => None,
        }
    }

    /// Remove the object item with the given key (case insensitive).
    pub fn delete_item_from_object(&mut self, key: &str) -> bool {
        self.detach_item_from_object(key).is_some()
    }

    /// Remove the object item with the given key (case sensitive).
    pub fn delete_item_from_object_case_sensitive(&mut self, key: &str) -> bool {
        self.detach_item_from_object_case_sensitive(key).is_some()
    }

    /// Replace the object item with the given key (case insensitive) with `item`.
    /// The replacement item keeps the original matched key.
    pub fn replace_item_in_object(&mut self, key: &str, item: Value) -> bool {
        match self {
            Value::Object(o) => {
                if let Some(index) = find_object_item_index(o, key, false) {
                    o[index].1 = item;
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    /// Replace the object item with the given key (case sensitive) with `item`.
    /// The replacement item keeps the original matched key.
    pub fn replace_item_in_object_case_sensitive(&mut self, key: &str, item: Value) -> bool {
        match self {
            Value::Object(o) => {
                if let Some(index) = find_object_item_index(o, key, true) {
                    o[index].1 = item;
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    /// Set the value to a new string if it is currently a string.
    pub fn set_string_value<S: Into<String>>(&mut self, value: S) -> bool {
        match self {
            Value::String(s) => {
                *s = value.into();
                true
            }
            _ => false,
        }
    }

    /// Set the value to a new number if it is currently a number.
    pub fn set_number_value(&mut self, value: f64) -> bool {
        match self {
            Value::Number(n) => {
                *n = Number::new(value);
                true
            }
            _ => false,
        }
    }

    /// Set the value to a new boolean if it is currently a boolean.
    pub fn set_bool_value(&mut self, value: bool) -> bool {
        match self {
            Value::Bool(_) => {
                *self = Value::Bool(value);
                true
            }
            _ => false,
        }
    }

    // ------------------------------------------------------------------
    // Convenience constructors for objects
    // ------------------------------------------------------------------

    /// Add a `null` item to the object with the given key and return a reference to it.
    pub fn add_null_to_object<S: Into<String>>(&mut self, key: S) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::Null);
        self.get_object_item_mut(&key)
    }

    /// Add a `true` item to the object with the given key and return a reference to it.
    pub fn add_true_to_object<S: Into<String>>(&mut self, key: S) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::Bool(true));
        self.get_object_item_mut(&key)
    }

    /// Add a `false` item to the object with the given key and return a reference to it.
    pub fn add_false_to_object<S: Into<String>>(&mut self, key: S) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::Bool(false));
        self.get_object_item_mut(&key)
    }

    /// Add a boolean item to the object with the given key and return a reference to it.
    pub fn add_bool_to_object<S: Into<String>>(&mut self, key: S, value: bool) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::Bool(value));
        self.get_object_item_mut(&key)
    }

    /// Add a number item to the object with the given key and return a reference to it.
    pub fn add_number_to_object<S: Into<String>>(&mut self, key: S, value: f64) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::Number(Number::new(value)));
        self.get_object_item_mut(&key)
    }

    /// Add a string item to the object with the given key and return a reference to it.
    pub fn add_string_to_object<S: Into<String>, V: Into<String>>(&mut self, key: S, value: V) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::String(value.into()));
        self.get_object_item_mut(&key)
    }

    /// Add a raw JSON item to the object with the given key and return a reference to it.
    pub fn add_raw_to_object<S: Into<String>, V: Into<String>>(&mut self, key: S, value: V) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::Raw(value.into()));
        self.get_object_item_mut(&key)
    }

    /// Add an object item to the object with the given key and return a reference to it.
    pub fn add_object_to_object<S: Into<String>>(&mut self, key: S) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::Object(Vec::new()));
        self.get_object_item_mut(&key)
    }

    /// Add an array item to the object with the given key and return a reference to it.
    pub fn add_array_to_object<S: Into<String>>(&mut self, key: S) -> Option<&mut Value> {
        let key = key.into();
        self.add_item_to_object(key.clone(), Value::Array(Vec::new()));
        self.get_object_item_mut(&key)
    }

    // ------------------------------------------------------------------
    // Printing helpers
    // ------------------------------------------------------------------

    /// Serialize the value to formatted JSON.
    #[must_use]
    pub fn print(&self) -> String {
        printer::print(self)
    }

    /// Serialize the value to compact JSON.
    #[must_use]
    pub fn print_unformatted(&self) -> String {
        printer::print_unformatted(self)
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.print())
    }
}

impl Index<usize> for Value {
    type Output = Value;

    fn index(&self, index: usize) -> &Self::Output {
        self.get_array_item(index).expect("array index out of bounds")
    }
}

impl IndexMut<usize> for Value {
    fn index_mut(&mut self, index: usize) -> &mut Self::Output {
        self.get_array_item_mut(index).expect("array index out of bounds")
    }
}

impl Index<&str> for Value {
    type Output = Value;

    fn index(&self, key: &str) -> &Self::Output {
        self.get_object_item_case_sensitive(key)
            .expect("object key not found")
    }
}

impl IndexMut<&str> for Value {
    fn index_mut(&mut self, key: &str) -> &mut Self::Output {
        self.get_object_item_case_sensitive_mut(key)
            .expect("object key not found")
    }
}

/// Compare two `f64` values using cJSON's relative epsilon comparison.
#[must_use]
pub fn compare_double(a: f64, b: f64) -> bool {
    if a == b {
        return true;
    }
    let max_val = a.abs().max(b.abs());
    (a - b).abs() <= max_val * f64::EPSILON
}

fn find_object_item<'a>(
    object: &'a [(String, Value)],
    key: &str,
    case_sensitive: bool,
) -> Option<&'a Value> {
    find_object_item_index(object, key, case_sensitive).map(|idx| &object[idx].1)
}

fn find_object_item_mut<'a>(
    object: &'a mut [(String, Value)],
    key: &str,
    case_sensitive: bool,
) -> Option<&'a mut Value> {
    find_object_item_index(object, key, case_sensitive).map(|idx| &mut object[idx].1)
}

fn find_object_item_index(
    object: &[(String, Value)],
    key: &str,
    case_sensitive: bool,
) -> Option<usize> {
    if case_sensitive {
        object.iter().position(|(k, _)| k == key)
    } else {
        object
            .iter()
            .position(|(k, _)| case_insensitive_eq(k, key))
    }
}

fn case_insensitive_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.chars().zip(b.chars()).all(|(ac, bc)| {
        ac.to_lowercase().eq(bc.to_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_and_accessors() {
        let mut v = Value::object();
        v.add_string_to_object("name", "test");
        assert_eq!(v.get_object_item("name").unwrap().as_str(), Some("test"));
        assert!(v.has_object_item("NAME"));
        assert!(!v.has_object_item("missing"));

        let mut arr = Value::array();
        arr.add_item_to_array(Value::number(42.0));
        arr.add_item_to_array(Value::string("hello"));
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0].as_f64(), Some(42.0));
        assert_eq!(arr[1].as_str(), Some("hello"));
    }

    #[test]
    fn compare_numbers() {
        assert!(Value::number(1.0) == Value::number(1.0));
        assert!(Value::number(1.0) != Value::number(2.0));
        assert!(Value::number(0.1 + 0.2).compare(&Value::number(0.3), true));
    }

    #[test]
    fn array_constructors() {
        let arr = Value::int_array(&[1, 2, 3]);
        assert_eq!(arr.len(), 3);
        assert_eq!(arr[0].as_i32(), Some(1));

        let arr = Value::double_array(&[1.5, 2.5]);
        assert_eq!(arr[0].as_f64(), Some(1.5));

        let arr = Value::string_array(&["a".to_string(), "b".to_string()]);
        assert_eq!(arr[1].as_str(), Some("b"));
    }

    #[test]
    fn set_values() {
        let mut s = Value::string("old");
        assert!(s.set_string_value("new"));
        assert_eq!(s.as_str(), Some("new"));

        let mut n = Value::number(1.0);
        assert!(n.set_number_value(2.0));
        assert_eq!(n.as_f64(), Some(2.0));

        let mut b = Value::Bool(true);
        assert!(b.set_bool_value(false));
        assert!(b.is_false());

        let mut other = Value::Null;
        assert!(!other.set_string_value("x"));
    }

    #[test]
    fn number_saturated_int() {
        assert_eq!(Number::new(1e30).as_i32(), i32::MAX);
        assert_eq!(Number::new(-1e30).as_i32(), i32::MIN);
        assert_eq!(Number::new(42.7).as_i32(), 42);
    }

    #[test]
    fn replace_and_detach() {
        let mut arr = Value::array_with([Value::number(1.0), Value::number(2.0)]);
        assert!(arr.replace_item_in_array(0, Value::number(10.0)));
        assert_eq!(arr[0].as_f64(), Some(10.0));
        assert!(arr.detach_item_from_array(1).is_some());
        assert_eq!(arr.len(), 1);

        let mut obj = Value::object();
        obj.add_string_to_object("k", "v");
        assert!(obj.replace_item_in_object("K", Value::number(5.0)));
        assert_eq!(obj["k"].as_f64(), Some(5.0));
        assert!(obj.detach_item_from_object("K").is_some());
        assert!(obj.as_object().unwrap().is_empty());
    }
}
