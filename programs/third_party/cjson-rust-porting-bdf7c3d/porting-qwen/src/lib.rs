//! cJSON port to idiomatic Rust
//!
//! This library provides JSON parsing and serialization.
//!
//! # Example
//!
//! ```
//! use cjson_safe_qwen::{parse, Value};
//!
//! let json = r#"{"name": "Alice", "age": 30}"#;
//! let value = parse(json).unwrap();
//! assert!(value.is_object());
//! ```

pub mod parser;
pub mod printer;

use std::collections::HashMap;

/// A JSON value.
#[derive(Debug, Clone)]
pub enum Value {
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(HashMap<String, Value>),
}

/// Error types returned by parsing and other operations.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Parse error with position information
    ParseError {
        /// Position in input where error occurred
        position: usize,
        /// Description of the error
        message: String,
    },
    /// Type mismatch error
    TypeError(String),
    /// Index out of bounds
    IndexOutOfBounds {
        /// Index that was accessed
        index: usize,
        /// Actual length
        len: usize,
    },
    /// Key not found in object
    KeyNotFound(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::ParseError { position, message } => {
                write!(f, "Parse error at position {}: {}", position, message)
            }
            Error::TypeError(msg) => write!(f, "Type error: {}", msg),
            Error::IndexOutOfBounds { index, len } => {
                write!(f, "Index {} out of bounds (len: {})", index, len)
            }
            Error::KeyNotFound(key) => write!(f, "Key '{}' not found", key),
        }
    }
}

impl std::error::Error for Error {}

/// Parse a JSON string into a Value.
///
/// # Example
/// ```
/// use cjson_safe_qwen::parse;
///
/// let value = parse(r#"{"name": "Bob"}"#).unwrap();
/// assert!(value.is_object());
/// ```
pub fn parse(input: &str) -> Result<Value, Error> {
    parser::parse(input)
}

/// Parse a JSON string into a Value, optionally requiring null termination.
///
/// The `require_null_terminated` parameter controls whether the input must
/// be null-terminated (i.e., end with `\0`).
pub fn parse_opts(input: &str, require_null_terminated: bool) -> Result<Value, Error> {
    parser::parse_opts(input, require_null_terminated)
}

/// Serialize a Value to JSON string with formatting (pretty print).
pub fn print(value: &Value) -> String {
    printer::print_formatted(value)
}

/// Serialize a Value to JSON string without formatting (compact).
pub fn print_unformatted(value: &Value) -> String {
    printer::print_compact(value)
}

pub use printer::print_compact;
pub use printer::print_formatted;

// Constructor functions (convenience methods)

/// Create a null value.
pub fn null() -> Value {
    Value::Null
}

/// Create a boolean value.
pub fn boolean(v: bool) -> Value {
    Value::Boolean(v)
}

/// Create a number value.
pub fn number(v: f64) -> Value {
    Value::Number(v)
}

/// Create a string value.
pub fn string(s: impl Into<String>) -> Value {
    Value::String(s.into())
}

/// Create an empty array.
pub fn array() -> Value {
    Value::Array(Vec::new())
}

/// Create an array from a slice of values.
pub fn array_from_slice(values: &[Value]) -> Value {
    Value::Array(values.to_vec())
}

/// Create an array from a vector of values.
pub fn array_from_vec(values: Vec<Value>) -> Value {
    Value::Array(values)
}

/// Create an empty object.
pub fn object() -> Value {
    Value::Object(HashMap::new())
}

/// Create an object from key-value pairs.
pub fn object_from_pairs(pairs: impl IntoIterator<Item = (impl Into<String>, Value)>) -> Value {
    Value::Object(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

// Type checking methods on Value

impl Value {
    /// Check if the value is null.
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Check if the value is a boolean.
    pub fn is_boolean(&self) -> bool {
        matches!(self, Value::Boolean(_))
    }

    /// Check if the value is a number.
    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_))
    }

    /// Check if the value is a string.
    pub fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }

    /// Check if the value is an array.
    pub fn is_array(&self) -> bool {
        matches!(self, Value::Array(_))
    }

    /// Check if the value is an object.
    pub fn is_object(&self) -> bool {
        matches!(self, Value::Object(_))
    }

    /// Get the value as a boolean if it is a boolean.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Boolean(v) => Some(*v),
            _ => None,
        }
    }

    /// Get the value as a number if it is a number.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(v) => Some(*v),
            _ => None,
        }
    }

    /// Get the value as a string slice if it is a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    /// Get the value as an array slice if it is an array.
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(v) => Some(v),
            _ => None,
        }
    }

    /// Get the value as an object map if it is an object.
    pub fn as_object(&self) -> Option<&HashMap<String, Value>> {
        match self {
            Value::Object(m) => Some(m),
            _ => None,
        }
    }

    /// Get an array item at the given index.
    pub fn get_array_item(&self, index: usize) -> Result<&Value, Error> {
        match self {
            Value::Array(items) => items.get(index).ok_or(Error::IndexOutOfBounds {
                index,
                len: items.len(),
            }),
            _ => Err(Error::TypeError("Expected array".to_string())),
        }
    }

    /// Get the array size.
    pub fn get_array_size(&self) -> Option<usize> {
        match self {
            Value::Array(items) => Some(items.len()),
            _ => None,
        }
    }

    /// Get an object item by key (case insensitive).
    pub fn get_object_item(&self, key: &str) -> Result<&Value, Error> {
        let lower_key = key.to_lowercase();
        match self {
            Value::Object(map) => map
                .iter()
                .find(|(k, _)| k.to_lowercase() == lower_key)
                .map(|(_, v)| v)
                .ok_or_else(|| Error::KeyNotFound(key.to_string())),
            _ => Err(Error::TypeError("Expected object".to_string())),
        }
    }

    /// Get an object item by key (case sensitive).
    pub fn get_object_item_cs(&self, key: &str) -> Result<&Value, Error> {
        match self {
            Value::Object(map) => map
                .get(key)
                .ok_or_else(|| Error::KeyNotFound(key.to_string())),
            _ => Err(Error::TypeError("Expected object".to_string())),
        }
    }
}

/// Check if an object has a key (case insensitive).
pub fn has_object_item(obj: &Value, key: &str) -> bool {
    if let Value::Object(map) = obj {
        let lower_key = key.to_lowercase();
        map.keys().any(|k| k.to_lowercase() == lower_key)
    } else {
        false
    }
}

/// Check if an object has a key (case sensitive).
pub fn has_object_item_cs(obj: &Value, key: &str) -> bool {
    obj.as_object().is_some_and(|m| m.contains_key(key))
}

/// Compare two Values for equality.
///
/// If `case_sensitive` is `false`, object keys are compared case-insensitively.
pub fn compare(a: &Value, b: &Value, case_sensitive: bool) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Boolean(a), Value::Boolean(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => {
            // Use approximate comparison for floating point
            (a - b).abs() <= f64::EPSILON * (a.abs() + b.abs()).max(1.0)
        }
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b.iter())
                    .all(|(a, b)| compare(a, b, case_sensitive))
        }
        (Value::Object(a), Value::Object(b)) => {
            if a.len() != b.len() {
                return false;
            }
            for (key, value) in a {
                let b_value = if case_sensitive {
                    b.get(key)
                } else {
                    let lower = key.to_lowercase();
                    b.iter()
                        .find(|(k, _)| k.to_lowercase() == lower)
                        .map(|(_, v)| v)
                };
                match b_value {
                    Some(v) => {
                        if !compare(value, v, case_sensitive) {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        }
        _ => false,
    }
}

/// Duplicate/copy a value.
pub fn duplicate(value: &Value) -> Value {
    value.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_null() {
        let v = parse("null").unwrap();
        assert!(v.is_null());
    }

    #[test]
    fn test_parse_boolean() {
        let v = parse("true").unwrap();
        assert!(v.is_boolean());
        assert_eq!(v.as_bool(), Some(true));

        let v = parse("false").unwrap();
        assert!(v.is_boolean());
        assert_eq!(v.as_bool(), Some(false));
    }

    #[test]
    fn test_parse_number() {
        let v = parse("42").unwrap();
        assert!(v.is_number());
        assert_eq!(v.as_f64(), Some(42.0));

        let v = parse("3.14").unwrap();
        assert!(v.is_number());
        assert_eq!(v.as_f64(), Some(3.14));
    }

    #[test]
    fn test_parse_string() {
        let v = parse(r#""hello""#).unwrap();
        assert!(v.is_string());
        assert_eq!(v.as_str(), Some("hello"));
    }

    #[test]
    fn test_parse_array() {
        let v = parse("[1, 2, 3]").unwrap();
        assert!(v.is_array());
        assert_eq!(v.get_array_size(), Some(3));
        assert_eq!(v.get_array_item(0).unwrap().as_f64(), Some(1.0));
    }

    #[test]
    fn test_parse_object() {
        let v = parse(r#"{"name": "Alice"}"#).unwrap();
        assert!(v.is_object());
    }

    #[test]
    fn test_print() {
        let v = parse(r#"{"name": "Alice", "age": 30}"#).unwrap();
        let json = print(&v);
        assert!(json.contains("Alice"));
        assert!(json.contains("30"));
    }

    #[test]
    fn test_compare() {
        let a = parse(r#"{"name": "Alice"}"#).unwrap();
        let b = parse(r#"{"name": "Alice"}"#).unwrap();
        assert!(compare(&a, &b, true));
    }
}
