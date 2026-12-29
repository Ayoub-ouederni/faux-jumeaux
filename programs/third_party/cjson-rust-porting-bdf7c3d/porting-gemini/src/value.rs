use crate::error::Error;

#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
    Raw(String),
}

impl JsonValue {
    // --- Type Checks ---
    pub fn is_null(&self) -> bool { matches!(self, JsonValue::Null) }
    pub fn is_bool(&self) -> bool { matches!(self, JsonValue::Bool(_)) }
    pub fn is_true(&self) -> bool { matches!(self, JsonValue::Bool(true)) }
    pub fn is_false(&self) -> bool { matches!(self, JsonValue::Bool(false)) }
    pub fn is_number(&self) -> bool { matches!(self, JsonValue::Number(_)) }
    pub fn is_string(&self) -> bool { matches!(self, JsonValue::String(_)) }
    pub fn is_array(&self) -> bool { matches!(self, JsonValue::Array(_)) }
    pub fn is_object(&self) -> bool { matches!(self, JsonValue::Object(_)) }
    pub fn is_raw(&self) -> bool { matches!(self, JsonValue::Raw(_)) }

    // --- Accessors ---
    pub fn as_number(&self) -> Option<f64> {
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

    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsonValue::String(s) => Some(s),
            JsonValue::Raw(s) => Some(s),
            _ => None,
        }
    }

    // --- Array/Object Query ---
    pub fn len(&self) -> usize {
        match self {
            JsonValue::Array(arr) => arr.len(),
            JsonValue::Object(obj) => obj.len(),
            _ => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn get_at(&self, index: usize) -> Option<&JsonValue> {
        match self {
            JsonValue::Array(arr) => arr.get(index),
            _ => None,
        }
    }

    pub fn get_at_mut(&mut self, index: usize) -> Option<&mut JsonValue> {
        match self {
            JsonValue::Array(arr) => arr.get_mut(index),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(obj) => {
                obj.iter().find(|(k, _)| k == key).map(|(_, v)| v)
            }
            _ => None,
        }
    }

    pub fn get_case_insensitive(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(obj) => {
                obj.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
            }
            _ => None,
        }
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut JsonValue> {
        match self {
            JsonValue::Object(obj) => {
                obj.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
            }
            _ => None,
        }
    }

    pub fn has_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    // --- Mutation ---
    pub fn push(&mut self, value: JsonValue) -> Result<(), Error> {
        match self {
            JsonValue::Array(arr) => {
                arr.push(value);
                Ok(())
            }
            _ => Err(Error::InvalidArray),
        }
    }

    pub fn insert(&mut self, index: usize, value: JsonValue) -> Result<(), Error> {
        match self {
            JsonValue::Array(arr) => {
                if index <= arr.len() {
                    arr.insert(index, value);
                    Ok(())
                } else {
                    Err(Error::IndexOutOfBounds)
                }
            }
            _ => Err(Error::InvalidArray),
        }
    }

    pub fn replace_at(&mut self, index: usize, value: JsonValue) -> Result<(), Error> {
        match self {
            JsonValue::Array(arr) => {
                if index < arr.len() {
                    arr[index] = value;
                    Ok(())
                } else {
                    Err(Error::IndexOutOfBounds)
                }
            }
            _ => Err(Error::InvalidArray)
        }
    }

    pub fn remove_at(&mut self, index: usize) -> Option<JsonValue> {
        match self {
            JsonValue::Array(arr) => {
                if index < arr.len() {
                    Some(arr.remove(index))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn add_item(&mut self, key: &str, value: JsonValue) -> Result<(), Error> {
        match self {
            JsonValue::Object(obj) => {
                obj.push((key.to_string(), value));
                Ok(())
            }
            _ => Err(Error::InvalidObject),
        }
    }

    pub fn replace_item(&mut self, key: &str, value: JsonValue) -> Result<(), Error> {
        match self {
            JsonValue::Object(obj) => {
                if let Some((_, v)) = obj.iter_mut().find(|(k, _)| k == key) {
                    *v = value;
                    Ok(())
                } else {
                    Err(Error::ItemNotFound)
                }
            }
            _ => Err(Error::InvalidObject),
        }
    }
    
    pub fn replace_item_case_sensitive(&mut self, key: &str, value: JsonValue) -> Result<(), Error> {
        match self {
            JsonValue::Object(obj) => {
                if let Some((_, v)) = obj.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
                    *v = value;
                    Ok(())
                } else {
                    Err(Error::ItemNotFound)
                }
            }
            _ => Err(Error::InvalidObject),
        }
    }

    pub fn remove_item(&mut self, key: &str) -> Option<JsonValue> {
        match self {
            JsonValue::Object(obj) => {
                 obj.iter().position(|(k, _)| k == key).map(|pos| obj.remove(pos).1)
            }
            _ => None,
        }
    }
    
    pub fn remove_item_case_sensitive(&mut self, key: &str) -> Option<JsonValue> {
        match self {
            JsonValue::Object(obj) => {
                 obj.iter().position(|(k, _)| k.eq_ignore_ascii_case(key)).map(|pos| obj.remove(pos).1)
            }
            _ => None,
        }
    }
    
    // --- Duplication ---
    pub fn duplicate_shallow(&self) -> JsonValue {
        match self {
            JsonValue::Array(_) => JsonValue::Array(Vec::new()),
            JsonValue::Object(_) => JsonValue::Object(Vec::new()),
            _ => self.clone(),
        }
    }

    // --- Comparison ---
    pub fn compare(&self, other: &JsonValue, case_sensitive: bool) -> bool {
        match (self, other) {
            (JsonValue::Null, JsonValue::Null) => true,
            (JsonValue::Bool(a), JsonValue::Bool(b)) => a == b,
            (JsonValue::Number(a), JsonValue::Number(b)) => (a - b).abs() < f64::EPSILON,
            (JsonValue::String(a), JsonValue::String(b)) => {
                 if case_sensitive { a == b } else { a.eq_ignore_ascii_case(b) }
            },
            (JsonValue::Raw(a), JsonValue::Raw(b)) => {
                 if case_sensitive { a == b } else { a.eq_ignore_ascii_case(b) }
            },
            (JsonValue::Array(a), JsonValue::Array(b)) => {
                if a.len() != b.len() { return false; }
                a.iter().zip(b.iter()).all(|(x, y)| x.compare(y, case_sensitive))
            }
            (JsonValue::Object(a), JsonValue::Object(b)) => {
                if a.len() != b.len() { return false; }
                a.iter().zip(b.iter()).all(|((k1, v1), (k2, v2))| {
                     let key_equal = if case_sensitive { k1 == k2 } else { k1.eq_ignore_ascii_case(k2) };
                     key_equal && v1.compare(v2, case_sensitive)
                })
            }
            _ => false,
        }
    }
}
