mod parser;
mod printer;

use std::fmt;

// -- Error type --

#[derive(Debug, Clone)]
pub enum Error {
    ParseError { position: usize, message: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::ParseError { position, message } => {
                write!(f, "parse error at position {}: {}", position, message)
            }
        }
    }
}

impl std::error::Error for Error {}

// -- Core JSON value type --

#[derive(Debug, Clone)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
    Raw(String),
}

// -- Parsing --

impl JsonValue {
    pub fn parse(input: &str) -> Result<JsonValue, Error> {
        parser::parse(input)
    }

    pub fn parse_with_opts(input: &str, require_null_terminated: bool) -> Result<JsonValue, Error> {
        parser::parse_with_opts(input, require_null_terminated)
    }
}

// -- Printing --

impl JsonValue {
    pub fn print(&self) -> String {
        printer::print_formatted(self)
    }

    pub fn print_unformatted(&self) -> String {
        printer::print_compact(self)
    }
}

impl fmt::Display for JsonValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.print_unformatted())
    }
}

// -- Type checking --

impl JsonValue {
    pub fn is_null(&self) -> bool {
        matches!(self, JsonValue::Null)
    }

    pub fn is_bool(&self) -> bool {
        matches!(self, JsonValue::Bool(_))
    }

    pub fn is_true(&self) -> bool {
        matches!(self, JsonValue::Bool(true))
    }

    pub fn is_false(&self) -> bool {
        matches!(self, JsonValue::Bool(false))
    }

    pub fn is_number(&self) -> bool {
        matches!(self, JsonValue::Number(_))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, JsonValue::String(_))
    }

    pub fn is_array(&self) -> bool {
        matches!(self, JsonValue::Array(_))
    }

    pub fn is_object(&self) -> bool {
        matches!(self, JsonValue::Object(_))
    }

    pub fn is_raw(&self) -> bool {
        matches!(self, JsonValue::Raw(_))
    }
}

// -- Value access --

impl JsonValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            JsonValue::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            JsonValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            JsonValue::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<JsonValue>> {
        match self {
            JsonValue::Array(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&[(String, JsonValue)]> {
        match self {
            JsonValue::Object(o) => Some(o),
            _ => None,
        }
    }

    pub fn as_object_mut(&mut self) -> Option<&mut Vec<(String, JsonValue)>> {
        match self {
            JsonValue::Object(o) => Some(o),
            _ => None,
        }
    }

    pub fn as_raw(&self) -> Option<&str> {
        match self {
            JsonValue::Raw(s) => Some(s),
            _ => None,
        }
    }

    pub fn get_string_value(&self) -> Option<&str> {
        self.as_str()
    }

    pub fn get_number_value(&self) -> Option<f64> {
        self.as_f64()
    }
}

// -- Tree query --

impl JsonValue {
    pub fn array_size(&self) -> usize {
        match self {
            JsonValue::Array(a) => a.len(),
            JsonValue::Object(o) => o.len(),
            _ => 0,
        }
    }

    pub fn get_array_item(&self, index: usize) -> Option<&JsonValue> {
        match self {
            JsonValue::Array(a) => a.get(index),
            _ => None,
        }
    }

    pub fn get_array_item_mut(&mut self, index: usize) -> Option<&mut JsonValue> {
        match self {
            JsonValue::Array(a) => a.get_mut(index),
            _ => None,
        }
    }

    /// Case-insensitive object item lookup (matches cJSON_GetObjectItem)
    pub fn get_item(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(items) => items
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// Case-sensitive object item lookup (matches cJSON_GetObjectItemCaseSensitive)
    pub fn get_item_case_sensitive(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn get_item_mut(&mut self, key: &str) -> Option<&mut JsonValue> {
        match self {
            JsonValue::Object(items) => items
                .iter_mut()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn has_item(&self, key: &str) -> bool {
        self.get_item(key).is_some()
    }

    pub fn has_item_case_sensitive(&self, key: &str) -> bool {
        self.get_item_case_sensitive(key).is_some()
    }
}

// -- Tree mutation --

impl JsonValue {
    pub fn add_item_to_array(&mut self, item: JsonValue) -> bool {
        match self {
            JsonValue::Array(a) => {
                a.push(item);
                true
            }
            _ => false,
        }
    }

    pub fn add_item_to_object(&mut self, key: &str, item: JsonValue) -> bool {
        match self {
            JsonValue::Object(items) => {
                items.push((key.to_string(), item));
                true
            }
            _ => false,
        }
    }

    pub fn detach_item_from_array(&mut self, index: usize) -> Option<JsonValue> {
        match self {
            JsonValue::Array(a) if index < a.len() => Some(a.remove(index)),
            _ => None,
        }
    }

    pub fn delete_item_from_array(&mut self, index: usize) {
        self.detach_item_from_array(index);
    }

    /// Case-insensitive detach (matches cJSON_DetachItemFromObject)
    pub fn detach_item_from_object(&mut self, key: &str) -> Option<JsonValue> {
        match self {
            JsonValue::Object(items) => {
                let pos = items.iter().position(|(k, _)| k.eq_ignore_ascii_case(key));
                pos.map(|i| items.remove(i).1)
            }
            _ => None,
        }
    }

    /// Case-sensitive detach
    pub fn detach_item_from_object_case_sensitive(&mut self, key: &str) -> Option<JsonValue> {
        match self {
            JsonValue::Object(items) => {
                let pos = items.iter().position(|(k, _)| k == key);
                pos.map(|i| items.remove(i).1)
            }
            _ => None,
        }
    }

    pub fn delete_item_from_object(&mut self, key: &str) {
        self.detach_item_from_object(key);
    }

    pub fn delete_item_from_object_case_sensitive(&mut self, key: &str) {
        self.detach_item_from_object_case_sensitive(key);
    }

    pub fn insert_item_in_array(&mut self, index: usize, item: JsonValue) -> bool {
        match self {
            JsonValue::Array(a) => {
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

    pub fn replace_item_in_array(&mut self, index: usize, item: JsonValue) -> bool {
        match self {
            JsonValue::Array(a) if index < a.len() => {
                a[index] = item;
                true
            }
            _ => false,
        }
    }

    /// Case-insensitive replace (matches cJSON_ReplaceItemInObject)
    pub fn replace_item_in_object(&mut self, key: &str, item: JsonValue) -> bool {
        match self {
            JsonValue::Object(items) => {
                if let Some(pos) = items.iter().position(|(k, _)| k.eq_ignore_ascii_case(key)) {
                    items[pos] = (key.to_string(), item);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    /// Case-sensitive replace
    pub fn replace_item_in_object_case_sensitive(&mut self, key: &str, item: JsonValue) -> bool {
        match self {
            JsonValue::Object(items) => {
                if let Some(pos) = items.iter().position(|(k, _)| k == key) {
                    items[pos] = (key.to_string(), item);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }
}

// -- Convenience constructors --

impl JsonValue {
    pub fn create_null() -> JsonValue {
        JsonValue::Null
    }

    pub fn create_true() -> JsonValue {
        JsonValue::Bool(true)
    }

    pub fn create_false() -> JsonValue {
        JsonValue::Bool(false)
    }

    pub fn create_bool(value: bool) -> JsonValue {
        JsonValue::Bool(value)
    }

    pub fn create_number(num: f64) -> JsonValue {
        JsonValue::Number(num)
    }

    pub fn create_string(s: &str) -> JsonValue {
        JsonValue::String(s.to_string())
    }

    pub fn create_raw(raw: &str) -> JsonValue {
        JsonValue::Raw(raw.to_string())
    }

    pub fn create_array() -> JsonValue {
        JsonValue::Array(Vec::new())
    }

    pub fn create_object() -> JsonValue {
        JsonValue::Object(Vec::new())
    }

    pub fn from_int_array(numbers: &[i32]) -> JsonValue {
        JsonValue::Array(numbers.iter().map(|&n| JsonValue::Number(n as f64)).collect())
    }

    pub fn from_float_array(numbers: &[f64]) -> JsonValue {
        JsonValue::Array(numbers.iter().map(|&n| JsonValue::Number(n)).collect())
    }

    pub fn from_string_array(strings: &[&str]) -> JsonValue {
        JsonValue::Array(
            strings
                .iter()
                .map(|&s| JsonValue::String(s.to_string()))
                .collect(),
        )
    }
}

// -- Convenience helpers (add to object and return the added value) --

impl JsonValue {
    pub fn add_null_to_object(&mut self, name: &str) -> Option<&JsonValue> {
        if self.add_item_to_object(name, JsonValue::Null) {
            self.get_item_case_sensitive(name)
        } else {
            None
        }
    }

    pub fn add_true_to_object(&mut self, name: &str) -> Option<&JsonValue> {
        if self.add_item_to_object(name, JsonValue::Bool(true)) {
            self.get_item_case_sensitive(name)
        } else {
            None
        }
    }

    pub fn add_false_to_object(&mut self, name: &str) -> Option<&JsonValue> {
        if self.add_item_to_object(name, JsonValue::Bool(false)) {
            self.get_item_case_sensitive(name)
        } else {
            None
        }
    }

    pub fn add_bool_to_object(&mut self, name: &str, value: bool) -> Option<&JsonValue> {
        if self.add_item_to_object(name, JsonValue::Bool(value)) {
            self.get_item_case_sensitive(name)
        } else {
            None
        }
    }

    pub fn add_number_to_object(&mut self, name: &str, number: f64) -> Option<&JsonValue> {
        if self.add_item_to_object(name, JsonValue::Number(number)) {
            self.get_item_case_sensitive(name)
        } else {
            None
        }
    }

    pub fn add_string_to_object(&mut self, name: &str, value: &str) -> Option<&JsonValue> {
        if self.add_item_to_object(name, JsonValue::String(value.to_string())) {
            self.get_item_case_sensitive(name)
        } else {
            None
        }
    }

    pub fn add_raw_to_object(&mut self, name: &str, raw: &str) -> Option<&JsonValue> {
        if self.add_item_to_object(name, JsonValue::Raw(raw.to_string())) {
            self.get_item_case_sensitive(name)
        } else {
            None
        }
    }

    pub fn add_object_to_object(&mut self, name: &str) -> Option<&mut JsonValue> {
        if self.add_item_to_object(name, JsonValue::Object(Vec::new())) {
            // Return mutable reference to the last item (which we just added)
            match self {
                JsonValue::Object(items) => items.last_mut().map(|(_, v)| v),
                _ => None,
            }
        } else {
            None
        }
    }

    pub fn add_array_to_object(&mut self, name: &str) -> Option<&mut JsonValue> {
        if self.add_item_to_object(name, JsonValue::Array(Vec::new())) {
            match self {
                JsonValue::Object(items) => items.last_mut().map(|(_, v)| v),
                _ => None,
            }
        } else {
            None
        }
    }
}

// -- Comparison --

impl PartialEq for JsonValue {
    fn eq(&self, other: &Self) -> bool {
        self.compare(other, true)
    }
}

impl JsonValue {
    /// Compare two JSON values. `case_sensitive` controls whether object keys
    /// are compared case-sensitively or case-insensitively.
    pub fn compare(&self, other: &JsonValue, case_sensitive: bool) -> bool {
        match (self, other) {
            (JsonValue::Null, JsonValue::Null) => true,
            (JsonValue::Bool(a), JsonValue::Bool(b)) => a == b,
            (JsonValue::Number(a), JsonValue::Number(b)) => compare_double(*a, *b),
            (JsonValue::String(a), JsonValue::String(b)) => a == b,
            (JsonValue::Raw(a), JsonValue::Raw(b)) => a == b,
            (JsonValue::Array(a), JsonValue::Array(b)) => {
                if a.len() != b.len() {
                    return false;
                }
                a.iter()
                    .zip(b.iter())
                    .all(|(x, y)| x.compare(y, case_sensitive))
            }
            (JsonValue::Object(a), JsonValue::Object(b)) => {
                // Check all items in a exist in b with equal values
                for (key, val_a) in a {
                    let val_b = if case_sensitive {
                        b.iter().find(|(k, _)| k == key).map(|(_, v)| v)
                    } else {
                        b.iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(key))
                            .map(|(_, v)| v)
                    };
                    match val_b {
                        Some(vb) if val_a.compare(vb, case_sensitive) => {}
                        _ => return false,
                    }
                }
                // Check all items in b exist in a (to ensure same size)
                for (key, val_b) in b {
                    let val_a = if case_sensitive {
                        a.iter().find(|(k, _)| k == key).map(|(_, v)| v)
                    } else {
                        a.iter()
                            .find(|(k, _)| k.eq_ignore_ascii_case(key))
                            .map(|(_, v)| v)
                    };
                    match val_a {
                        Some(va) if val_b.compare(va, case_sensitive) => {}
                        _ => return false,
                    }
                }
                true
            }
            _ => false,
        }
    }
}

fn compare_double(a: f64, b: f64) -> bool {
    let max_val = a.abs().max(b.abs());
    (a - b).abs() <= max_val * f64::EPSILON
}

// -- Minify --

pub fn minify(json: &str) -> String {
    let bytes = json.as_bytes();
    let mut output = String::with_capacity(json.len());
    let mut i = 0;

    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' | b'\r' | b'\n' => {
                i += 1;
            }
            b'/' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    // Single-line comment
                    i += 2;
                    while i < bytes.len() && bytes[i] != b'\n' {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += 1; // skip \n
                    }
                } else if i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    // Multi-line comment
                    i += 2;
                    while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                        i += 1;
                    }
                    if i + 1 < bytes.len() {
                        i += 2; // skip */
                    }
                } else {
                    output.push(bytes[i] as char);
                    i += 1;
                }
            }
            b'"' => {
                // Copy string verbatim
                output.push('"');
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        output.push(bytes[i] as char);
                        output.push(bytes[i + 1] as char);
                        i += 2;
                    } else if bytes[i] == b'"' {
                        output.push('"');
                        i += 1;
                        break;
                    } else {
                        output.push(bytes[i] as char);
                        i += 1;
                    }
                }
            }
            _ => {
                output.push(bytes[i] as char);
                i += 1;
            }
        }
    }

    output
}

// -- Iterator support --

impl JsonValue {
    pub fn iter(&self) -> JsonIter<'_> {
        match self {
            JsonValue::Array(a) => JsonIter::Array(a.iter()),
            JsonValue::Object(o) => JsonIter::Object(o.iter()),
            _ => JsonIter::Empty,
        }
    }
}

pub enum JsonIter<'a> {
    Array(std::slice::Iter<'a, JsonValue>),
    Object(std::slice::Iter<'a, (String, JsonValue)>),
    Empty,
}

impl<'a> Iterator for JsonIter<'a> {
    type Item = &'a JsonValue;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            JsonIter::Array(iter) => iter.next(),
            JsonIter::Object(iter) => iter.next().map(|(_, v)| v),
            JsonIter::Empty => None,
        }
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // -- Type checking tests --

    #[test]
    fn type_checks() {
        assert!(JsonValue::Null.is_null());
        assert!(!JsonValue::Null.is_bool());
        assert!(!JsonValue::Null.is_number());

        assert!(JsonValue::Bool(true).is_bool());
        assert!(JsonValue::Bool(true).is_true());
        assert!(!JsonValue::Bool(true).is_false());

        assert!(JsonValue::Bool(false).is_bool());
        assert!(JsonValue::Bool(false).is_false());
        assert!(!JsonValue::Bool(false).is_true());

        assert!(JsonValue::Number(1.0).is_number());
        assert!(JsonValue::String("x".to_string()).is_string());
        assert!(JsonValue::Array(vec![]).is_array());
        assert!(JsonValue::Object(vec![]).is_object());
        assert!(JsonValue::Raw("x".to_string()).is_raw());
    }

    // -- Value access tests --

    #[test]
    fn value_access() {
        assert_eq!(JsonValue::String("hello".to_string()).as_str(), Some("hello"));
        assert_eq!(JsonValue::Number(42.0).as_f64(), Some(42.0));
        assert_eq!(JsonValue::Bool(true).as_bool(), Some(true));
        assert_eq!(JsonValue::Null.as_str(), None);
        assert_eq!(JsonValue::Null.as_f64(), None);
    }

    #[test]
    fn array_access() {
        let arr = JsonValue::Array(vec![
            JsonValue::Number(1.0),
            JsonValue::Number(2.0),
        ]);
        assert_eq!(arr.as_array().unwrap().len(), 2);
        assert_eq!(arr.get_array_item(0).unwrap().as_f64(), Some(1.0));
        assert_eq!(arr.get_array_item(1).unwrap().as_f64(), Some(2.0));
        assert!(arr.get_array_item(2).is_none());
    }

    #[test]
    fn object_access() {
        let obj = JsonValue::Object(vec![
            ("name".to_string(), JsonValue::String("test".to_string())),
            ("value".to_string(), JsonValue::Number(42.0)),
        ]);
        assert_eq!(
            obj.get_item("name").unwrap().as_str(),
            Some("test")
        );
        assert_eq!(
            obj.get_item("NAME").unwrap().as_str(),
            Some("test")
        );
        assert!(obj.get_item_case_sensitive("NAME").is_none());
        assert!(obj.has_item("value"));
        assert!(!obj.has_item("missing"));
    }

    // -- Tree mutation tests --

    #[test]
    fn array_mutation() {
        let mut arr = JsonValue::Array(vec![]);

        assert!(arr.add_item_to_array(JsonValue::Number(1.0)));
        assert!(arr.add_item_to_array(JsonValue::Number(2.0)));
        assert!(arr.add_item_to_array(JsonValue::Number(3.0)));
        assert_eq!(arr.array_size(), 3);

        // Insert at index 1
        assert!(arr.insert_item_in_array(1, JsonValue::Number(1.5)));
        assert_eq!(arr.array_size(), 4);
        assert_eq!(arr.get_array_item(1).unwrap().as_f64(), Some(1.5));

        // Replace at index 0
        assert!(arr.replace_item_in_array(0, JsonValue::Number(0.0)));
        assert_eq!(arr.get_array_item(0).unwrap().as_f64(), Some(0.0));

        // Detach
        let detached = arr.detach_item_from_array(0).unwrap();
        assert_eq!(detached.as_f64(), Some(0.0));
        assert_eq!(arr.array_size(), 3);

        // Delete
        arr.delete_item_from_array(0);
        assert_eq!(arr.array_size(), 2);
    }

    #[test]
    fn object_mutation() {
        let mut obj = JsonValue::Object(vec![]);

        assert!(obj.add_item_to_object("key1", JsonValue::Number(1.0)));
        assert!(obj.add_item_to_object("key2", JsonValue::String("hello".to_string())));
        assert_eq!(obj.array_size(), 2);

        // Replace
        assert!(obj.replace_item_in_object("key1", JsonValue::Number(2.0)));
        assert_eq!(obj.get_item("key1").unwrap().as_f64(), Some(2.0));

        // Detach
        let detached = obj.detach_item_from_object("key2").unwrap();
        assert_eq!(detached.as_str(), Some("hello"));
        assert_eq!(obj.array_size(), 1);

        // Delete
        obj.delete_item_from_object("key1");
        assert_eq!(obj.array_size(), 0);
    }

    #[test]
    fn insert_beyond_array_end() {
        let mut arr = JsonValue::Array(vec![JsonValue::Number(1.0)]);
        assert!(arr.insert_item_in_array(100, JsonValue::Number(2.0)));
        assert_eq!(arr.array_size(), 2);
    }

    // -- Convenience constructor tests --

    #[test]
    fn convenience_constructors() {
        assert!(JsonValue::create_null().is_null());
        assert!(JsonValue::create_true().is_true());
        assert!(JsonValue::create_false().is_false());
        assert!(JsonValue::create_bool(true).is_true());
        assert_eq!(JsonValue::create_number(3.14).as_f64(), Some(3.14));
        assert_eq!(JsonValue::create_string("hi").as_str(), Some("hi"));
        assert!(JsonValue::create_array().is_array());
        assert!(JsonValue::create_object().is_object());
        assert!(JsonValue::create_raw("{raw}").is_raw());
    }

    #[test]
    fn array_from_ints() {
        let arr = JsonValue::from_int_array(&[1, 2, 3]);
        assert_eq!(arr.array_size(), 3);
        assert_eq!(arr.get_array_item(0).unwrap().as_f64(), Some(1.0));
    }

    #[test]
    fn array_from_floats() {
        let arr = JsonValue::from_float_array(&[1.1, 2.2]);
        assert_eq!(arr.array_size(), 2);
    }

    #[test]
    fn array_from_strings() {
        let arr = JsonValue::from_string_array(&["a", "b", "c"]);
        assert_eq!(arr.array_size(), 3);
        assert_eq!(arr.get_array_item(1).unwrap().as_str(), Some("b"));
    }

    // -- Convenience add-to-object tests --

    #[test]
    fn add_to_object_helpers() {
        let mut obj = JsonValue::create_object();
        assert!(obj.add_null_to_object("n").is_some());
        assert!(obj.add_true_to_object("t").is_some());
        assert!(obj.add_false_to_object("f").is_some());
        assert!(obj.add_bool_to_object("b", true).is_some());
        assert!(obj.add_number_to_object("num", 42.0).is_some());
        assert!(obj.add_string_to_object("s", "hello").is_some());
        assert_eq!(obj.array_size(), 6);
    }

    // -- Comparison tests --

    #[test]
    fn compare_equal() {
        let a = JsonValue::parse(r#"{"a": 1, "b": [true, null]}"#).unwrap();
        let b = JsonValue::parse(r#"{"a": 1, "b": [true, null]}"#).unwrap();
        assert!(a.compare(&b, true));
    }

    #[test]
    fn compare_case_insensitive_keys() {
        let a = JsonValue::Object(vec![("Key".to_string(), JsonValue::Number(1.0))]);
        let b = JsonValue::Object(vec![("key".to_string(), JsonValue::Number(1.0))]);
        assert!(a.compare(&b, false));
        assert!(!a.compare(&b, true));
    }

    #[test]
    fn compare_different_types() {
        assert!(!JsonValue::Null.compare(&JsonValue::Bool(false), true));
    }

    #[test]
    fn compare_arrays_different_length() {
        let a = JsonValue::Array(vec![JsonValue::Number(1.0)]);
        let b = JsonValue::Array(vec![JsonValue::Number(1.0), JsonValue::Number(2.0)]);
        assert!(!a.compare(&b, true));
    }

    // -- Clone test (Duplicate equivalent) --

    #[test]
    fn clone_deep_copy() {
        let original = JsonValue::parse(r#"{"a": [1, 2, {"b": "c"}]}"#).unwrap();
        let cloned = original.clone();
        assert!(original.compare(&cloned, true));
    }

    // -- Minify tests --

    #[test]
    fn minify_removes_whitespace() {
        let json = "  { \"key\" : \"value\" ,  \"arr\" : [ 1 , 2 ] } ";
        let minified = minify(json);
        assert_eq!(minified, "{\"key\":\"value\",\"arr\":[1,2]}");
    }

    #[test]
    fn minify_preserves_string_whitespace() {
        let json = r#"{"key": "hello world"}"#;
        let minified = minify(json);
        assert_eq!(minified, r#"{"key":"hello world"}"#);
    }

    #[test]
    fn minify_strips_comments() {
        let json = "{ // comment\n\"key\": 1 /* block */ }";
        let minified = minify(json);
        assert_eq!(minified, "{\"key\":1}");
    }

    // -- Round-trip tests --

    #[test]
    fn round_trip_null() {
        let v = JsonValue::parse("null").unwrap();
        let s = v.print_unformatted();
        let v2 = JsonValue::parse(&s).unwrap();
        assert!(v.compare(&v2, true));
    }

    #[test]
    fn round_trip_bool() {
        for input in &["true", "false"] {
            let v = JsonValue::parse(input).unwrap();
            let s = v.print_unformatted();
            let v2 = JsonValue::parse(&s).unwrap();
            assert!(v.compare(&v2, true));
        }
    }

    #[test]
    fn round_trip_number() {
        for input in &["0", "42", "-1", "3.14", "1e10", "1.5e-3"] {
            let v = JsonValue::parse(input).unwrap();
            let s = v.print_unformatted();
            let v2 = JsonValue::parse(&s).unwrap();
            assert!(v.compare(&v2, true), "round-trip failed for {}", input);
        }
    }

    #[test]
    fn round_trip_string() {
        let inputs = &[
            r#""""#,           // empty string
            r#""hello""#,
            r#""hello\nworld""#,
            r#""tab\there""#,
            r#""quote\"here""#,
            r#""backslash\\here""#,
            r#""slash\/here""#,
        ];
        for input in inputs {
            let v = JsonValue::parse(input).unwrap();
            let s = v.print_unformatted();
            let v2 = JsonValue::parse(&s).unwrap();
            assert!(v.compare(&v2, true), "round-trip failed for {}", input);
        }
    }

    #[test]
    fn round_trip_complex() {
        let input = r#"{"name":"test","values":[1,2.5,true,null,{"nested":"obj"}],"empty":[]}"#;
        let v = JsonValue::parse(input).unwrap();
        let s = v.print_unformatted();
        let v2 = JsonValue::parse(&s).unwrap();
        assert!(v.compare(&v2, true));
    }

    #[test]
    fn round_trip_formatted() {
        let input = r#"{"name": "test", "arr": [1, 2, 3]}"#;
        let v = JsonValue::parse(input).unwrap();
        let formatted = v.print();
        let v2 = JsonValue::parse(&formatted).unwrap();
        assert!(v.compare(&v2, true));
    }

    // -- Display trait --

    #[test]
    fn display_trait() {
        let v = JsonValue::Number(42.0);
        assert_eq!(format!("{}", v), "42");
    }

    // -- Error display --

    #[test]
    fn error_display() {
        let err = Error::ParseError {
            position: 5,
            message: "test error".to_string(),
        };
        assert_eq!(format!("{}", err), "parse error at position 5: test error");
    }

    // -- Iterator tests --

    #[test]
    fn iterate_array() {
        let arr = JsonValue::Array(vec![
            JsonValue::Number(1.0),
            JsonValue::Number(2.0),
        ]);
        let count = arr.iter().count();
        assert_eq!(count, 2);
    }

    #[test]
    fn iterate_object() {
        let obj = JsonValue::Object(vec![
            ("a".to_string(), JsonValue::Null),
            ("b".to_string(), JsonValue::Null),
        ]);
        let count = obj.iter().count();
        assert_eq!(count, 2);
    }

    #[test]
    fn iterate_non_container() {
        let v = JsonValue::Null;
        assert_eq!(v.iter().count(), 0);
    }

    // -- Edge case tests --

    #[test]
    fn parse_deeply_nested_array() {
        let mut json = String::new();
        for _ in 0..100 {
            json.push('[');
        }
        json.push_str("null");
        for _ in 0..100 {
            json.push(']');
        }
        let v = JsonValue::parse(&json).unwrap();
        assert!(v.is_array());
    }

    #[test]
    fn parse_nesting_limit() {
        let mut json = String::new();
        for _ in 0..1001 {
            json.push('[');
        }
        json.push_str("null");
        for _ in 0..1001 {
            json.push(']');
        }
        assert!(JsonValue::parse(&json).is_err());
    }

    #[test]
    fn large_number() {
        let v = JsonValue::parse("1e308").unwrap();
        assert!(v.is_number());
    }

    #[test]
    fn negative_zero() {
        let v = JsonValue::parse("-0").unwrap();
        assert!(v.is_number());
    }

    #[test]
    fn empty_containers() {
        let v = JsonValue::parse("[]").unwrap();
        assert_eq!(v.array_size(), 0);
        let v = JsonValue::parse("{}").unwrap();
        assert_eq!(v.array_size(), 0);
    }

    #[test]
    fn mutation_on_wrong_type() {
        let mut v = JsonValue::Null;
        assert!(!v.add_item_to_array(JsonValue::Null));
        assert!(!v.add_item_to_object("key", JsonValue::Null));
        assert!(!v.insert_item_in_array(0, JsonValue::Null));
        assert!(!v.replace_item_in_array(0, JsonValue::Null));
        assert!(v.detach_item_from_array(0).is_none());
        assert!(v.detach_item_from_object("key").is_none());
    }
}

// -- Integration tests with original test files --

#[cfg(test)]
mod integration_tests {
    use super::*;

    fn test_parse_and_round_trip(input: &str) {
        let value = JsonValue::parse(input).expect("failed to parse");

        // Round-trip: compact
        let compact = value.print_unformatted();
        let value2 = JsonValue::parse(&compact).expect("failed to parse compact output");
        assert!(
            value.compare(&value2, true),
            "compact round-trip mismatch"
        );

        // Round-trip: formatted
        let formatted = value.print();
        let value3 = JsonValue::parse(&formatted).expect("failed to parse formatted output");
        assert!(
            value.compare(&value3, true),
            "formatted round-trip mismatch"
        );
    }

    #[test]
    fn integration_test1() {
        let input = include_str!("../../original/tests/inputs/test1");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test1.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test2() {
        let input = include_str!("../../original/tests/inputs/test2");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test2.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test3() {
        let input = include_str!("../../original/tests/inputs/test3");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test3.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test4() {
        let input = include_str!("../../original/tests/inputs/test4");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test4.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test5() {
        let input = include_str!("../../original/tests/inputs/test5");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test5.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test7() {
        let input = include_str!("../../original/tests/inputs/test7");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test7.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test8() {
        let input = include_str!("../../original/tests/inputs/test8");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test8.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test9() {
        let input = include_str!("../../original/tests/inputs/test9");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test9.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test10() {
        let input = include_str!("../../original/tests/inputs/test10");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test10.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn integration_test11() {
        let input = include_str!("../../original/tests/inputs/test11");
        test_parse_and_round_trip(input);

        let expected = include_str!("../../original/tests/inputs/test11.expected");
        let value = JsonValue::parse(input).unwrap();
        let formatted = value.print();
        assert_eq!(formatted, expected);
    }

    #[test]
    fn reject_overflow_to_infinity() {
        // Regression FINDING-6: 9E999 parses to f64::INFINITY, which prints
        // as "null" but reparses as Null — roundtrip fails. Reject at parse.
        assert!(JsonValue::parse("9E999").is_err());
        assert!(JsonValue::parse("-1e309").is_err());
        assert!(JsonValue::parse("1e308").is_ok()); // within f64 range
    }

    // test6 is HTML (not JSON) — it should fail to parse
    #[test]
    fn integration_test6() {
        let input = include_str!("../../original/tests/inputs/test6");
        assert!(JsonValue::parse(input).is_err());
    }
}
