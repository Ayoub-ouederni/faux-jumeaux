#![forbid(unsafe_code)]

mod parser;
mod printer;

use std::fmt;

pub const VERSION: &str = "1.7.19";
pub const DEFAULT_NESTING_LIMIT: usize = 1_000;
pub const DEFAULT_CIRCULAR_LIMIT: usize = 10_000;

#[derive(Clone, Debug)]
pub enum CJson {
    Invalid,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<CJson>),
    Object(Vec<CJsonEntry>),
    Raw(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CJsonEntry {
    pub key: String,
    pub value: CJson,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseOptions {
    pub require_null_terminated: bool,
    pub nesting_limit: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParseOutput {
    pub value: CJson,
    pub parse_end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub kind: ErrorKind,
    pub offset: usize,
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    EmptyInput,
    UnexpectedEnd,
    UnexpectedToken(u8),
    InvalidNumber,
    InvalidEscape(u8),
    InvalidUnicodeEscape,
    InvalidUtf8,
    TrailingCharacters,
    NestingLimitExceeded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrintError {
    InvalidValue,
    BufferTooSmall { needed: usize },
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            require_null_terminated: false,
            nesting_limit: DEFAULT_NESTING_LIMIT,
        }
    }
}

impl CJsonEntry {
    pub fn new<K: Into<String>>(key: K, value: CJson) -> Self {
        Self {
            key: key.into(),
            value,
        }
    }
}

impl PartialEq for CJson {
    fn eq(&self, other: &Self) -> bool {
        use CJson::*;

        match (self, other) {
            (Invalid, Invalid) => true,
            (Null, Null) => true,
            (Bool(a), Bool(b)) => a == b,
            (Number(a), Number(b)) => a.to_bits() == b.to_bits(),
            (String(a), String(b)) => a == b,
            (Array(a), Array(b)) => a == b,
            (Object(a), Object(b)) => a == b,
            (Raw(a), Raw(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for CJson {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} at line {}, column {} (byte {})",
            self.kind, self.line, self.column, self.offset
        )
    }
}

impl std::error::Error for Error {}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::EmptyInput => f.write_str("empty input"),
            ErrorKind::UnexpectedEnd => f.write_str("unexpected end of input"),
            ErrorKind::UnexpectedToken(token) => {
                if token.is_ascii_graphic() || *token == b' ' {
                    write!(f, "unexpected token '{}'", char::from(*token))
                } else {
                    write!(f, "unexpected token 0x{token:02x}")
                }
            }
            ErrorKind::InvalidNumber => f.write_str("invalid number"),
            ErrorKind::InvalidEscape(token) => {
                if token.is_ascii_graphic() || *token == b' ' {
                    write!(f, "invalid escape sequence '\\{}'", char::from(*token))
                } else {
                    write!(f, "invalid escape sequence '\\x{token:02x}'")
                }
            }
            ErrorKind::InvalidUnicodeEscape => f.write_str("invalid unicode escape"),
            ErrorKind::InvalidUtf8 => f.write_str("invalid utf-8"),
            ErrorKind::TrailingCharacters => f.write_str("trailing characters after JSON value"),
            ErrorKind::NestingLimitExceeded => f.write_str("nesting limit exceeded"),
        }
    }
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PrintError::InvalidValue => f.write_str("cannot print an invalid value"),
            PrintError::BufferTooSmall { needed } => {
                write!(f, "buffer too small, need at least {needed} bytes")
            }
        }
    }
}

impl std::error::Error for PrintError {}

impl CJson {
    pub fn invalid() -> Self {
        Self::Invalid
    }

    pub fn null() -> Self {
        Self::Null
    }

    pub fn bool(value: bool) -> Self {
        Self::Bool(value)
    }

    pub fn number(value: f64) -> Self {
        Self::Number(value)
    }

    pub fn string<S: Into<String>>(value: S) -> Self {
        Self::String(value.into())
    }

    pub fn raw<S: Into<String>>(value: S) -> Self {
        Self::Raw(value.into())
    }

    pub fn array() -> Self {
        Self::Array(Vec::new())
    }

    pub fn object() -> Self {
        Self::Object(Vec::new())
    }

    pub fn string_reference<S: Into<String>>(value: S) -> Self {
        Self::string(value)
    }

    pub fn object_reference(child: &Self) -> Option<Self> {
        match child {
            Self::Object(_) => Some(child.clone()),
            _ => None,
        }
    }

    pub fn array_reference(child: &Self) -> Option<Self> {
        match child {
            Self::Array(_) => Some(child.clone()),
            _ => None,
        }
    }

    pub fn parse(input: &str) -> Result<Self, Error> {
        Ok(parser::parse_bytes_with_options(input.as_bytes(), ParseOptions::default())?.value)
    }

    pub fn parse_with_length(input: &[u8], buffer_length: usize) -> Result<Self, Error> {
        Ok(parse_bytes_with_length(input, buffer_length)?.value)
    }

    pub fn parse_with_options(input: &[u8], options: ParseOptions) -> Result<ParseOutput, Error> {
        parser::parse_bytes_with_options(input, options)
    }

    pub fn print(&self) -> Result<String, PrintError> {
        printer::print(self, true, 256)
    }

    pub fn print_unformatted(&self) -> Result<String, PrintError> {
        printer::print(self, false, 256)
    }

    pub fn print_buffered(&self, prebuffer: usize, formatted: bool) -> Result<String, PrintError> {
        printer::print(self, formatted, prebuffer.max(1))
    }

    pub fn print_preallocated(
        &self,
        buffer: &mut [u8],
        formatted: bool,
    ) -> Result<usize, PrintError> {
        let rendered = printer::print(self, formatted, buffer.len())?;
        let needed = rendered.len() + 1;
        if buffer.len() < needed {
            return Err(PrintError::BufferTooSmall { needed });
        }

        buffer[..rendered.len()].copy_from_slice(rendered.as_bytes());
        buffer[rendered.len()] = 0;
        Ok(rendered.len())
    }

    pub fn len(&self) -> usize {
        match self {
            Self::Array(items) => items.len(),
            Self::Object(entries) => entries.len(),
            _ => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn array_item(&self, index: usize) -> Option<&Self> {
        match self {
            Self::Array(items) => items.get(index),
            _ => None,
        }
    }

    pub fn array_item_mut(&mut self, index: usize) -> Option<&mut Self> {
        match self {
            Self::Array(items) => items.get_mut(index),
            _ => None,
        }
    }

    pub fn object_item(&self, key: &str) -> Option<&Self> {
        self.find_object_entry(key, false).map(|entry| &entry.value)
    }

    pub fn object_item_mut(&mut self, key: &str) -> Option<&mut Self> {
        let index = self.find_object_entry_index(key, false)?;
        match self {
            Self::Object(entries) => Some(&mut entries[index].value),
            _ => None,
        }
    }

    pub fn object_item_case_sensitive(&self, key: &str) -> Option<&Self> {
        self.find_object_entry(key, true).map(|entry| &entry.value)
    }

    pub fn object_item_case_sensitive_mut(&mut self, key: &str) -> Option<&mut Self> {
        let index = self.find_object_entry_index(key, true)?;
        match self {
            Self::Object(entries) => Some(&mut entries[index].value),
            _ => None,
        }
    }

    pub fn has_object_item(&self, key: &str) -> bool {
        self.object_item(key).is_some()
    }

    pub fn object_entries(&self) -> Option<&[CJsonEntry]> {
        match self {
            Self::Object(entries) => Some(entries),
            _ => None,
        }
    }

    pub fn object_entries_mut(&mut self) -> Option<&mut [CJsonEntry]> {
        match self {
            Self::Object(entries) => Some(entries),
            _ => None,
        }
    }

    pub fn array_items(&self) -> Option<&[CJson]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn array_items_mut(&mut self) -> Option<&mut [CJson]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn string_value(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value.as_str()),
            _ => None,
        }
    }

    pub fn number_value(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    pub fn number_value_or_nan(&self) -> f64 {
        self.number_value().unwrap_or(f64::NAN)
    }

    pub fn saturated_i32_value(&self) -> Option<i32> {
        self.number_value().map(saturated_i32)
    }

    pub fn is_invalid(&self) -> bool {
        matches!(self, Self::Invalid)
    }

    pub fn is_false(&self) -> bool {
        matches!(self, Self::Bool(false))
    }

    pub fn is_true(&self) -> bool {
        matches!(self, Self::Bool(true))
    }

    pub fn is_bool(&self) -> bool {
        matches!(self, Self::Bool(_))
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Self::Number(_))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }

    pub fn is_array(&self) -> bool {
        matches!(self, Self::Array(_))
    }

    pub fn is_object(&self) -> bool {
        matches!(self, Self::Object(_))
    }

    pub fn is_raw(&self) -> bool {
        matches!(self, Self::Raw(_))
    }

    pub fn add_item_to_array(&mut self, item: CJson) -> Option<&mut Self> {
        match self {
            Self::Array(items) => {
                items.push(item);
                items.last_mut()
            }
            _ => None,
        }
    }

    pub fn add_item_to_object<K: Into<String>>(
        &mut self,
        key: K,
        item: CJson,
    ) -> Option<&mut Self> {
        match self {
            Self::Object(entries) => {
                entries.push(CJsonEntry::new(key, item));
                entries.last_mut().map(|entry| &mut entry.value)
            }
            _ => None,
        }
    }

    pub fn add_item_to_object_cs<K: Into<String>>(
        &mut self,
        key: K,
        item: CJson,
    ) -> Option<&mut Self> {
        self.add_item_to_object(key, item)
    }

    pub fn add_item_reference_to_array(&mut self, item: &CJson) -> Option<&mut Self> {
        self.add_item_to_array(item.clone())
    }

    pub fn add_item_reference_to_object<K: Into<String>>(
        &mut self,
        key: K,
        item: &CJson,
    ) -> Option<&mut Self> {
        self.add_item_to_object(key, item.clone())
    }

    pub fn add_null_to_object<K: Into<String>>(&mut self, key: K) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::Null)
    }

    pub fn add_true_to_object<K: Into<String>>(&mut self, key: K) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::Bool(true))
    }

    pub fn add_false_to_object<K: Into<String>>(&mut self, key: K) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::Bool(false))
    }

    pub fn add_bool_to_object<K: Into<String>>(
        &mut self,
        key: K,
        value: bool,
    ) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::Bool(value))
    }

    pub fn add_number_to_object<K: Into<String>>(
        &mut self,
        key: K,
        value: f64,
    ) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::Number(value))
    }

    pub fn add_string_to_object<K: Into<String>, S: Into<String>>(
        &mut self,
        key: K,
        value: S,
    ) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::String(value.into()))
    }

    pub fn add_raw_to_object<K: Into<String>, S: Into<String>>(
        &mut self,
        key: K,
        value: S,
    ) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::Raw(value.into()))
    }

    pub fn add_object_to_object<K: Into<String>>(&mut self, key: K) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::Object(Vec::new()))
    }

    pub fn add_array_to_object<K: Into<String>>(&mut self, key: K) -> Option<&mut Self> {
        self.add_item_to_object(key, Self::Array(Vec::new()))
    }

    pub fn detach_item_via_ptr(&mut self, target: *const CJson) -> Option<CJson> {
        match self {
            Self::Array(items) => {
                let index = items
                    .iter()
                    .position(|item| std::ptr::eq(item as *const CJson, target))?;
                Some(items.remove(index))
            }
            Self::Object(entries) => {
                let index = entries
                    .iter()
                    .position(|entry| std::ptr::eq(&entry.value as *const CJson, target))?;
                Some(entries.remove(index).value)
            }
            _ => None,
        }
    }

    pub fn detach_item_from_array(&mut self, index: usize) -> Option<CJson> {
        match self {
            Self::Array(items) if index < items.len() => Some(items.remove(index)),
            _ => None,
        }
    }

    pub fn delete_item_from_array(&mut self, index: usize) -> bool {
        self.detach_item_from_array(index).is_some()
    }

    pub fn detach_item_from_object(&mut self, key: &str) -> Option<CJson> {
        self.detach_item_from_object_impl(key, false)
    }

    pub fn detach_item_from_object_case_sensitive(&mut self, key: &str) -> Option<CJson> {
        self.detach_item_from_object_impl(key, true)
    }

    pub fn delete_item_from_object(&mut self, key: &str) -> bool {
        self.detach_item_from_object(key).is_some()
    }

    pub fn delete_item_from_object_case_sensitive(&mut self, key: &str) -> bool {
        self.detach_item_from_object_case_sensitive(key).is_some()
    }

    pub fn insert_item_in_array(&mut self, index: usize, item: CJson) -> bool {
        match self {
            Self::Array(items) => {
                if index >= items.len() {
                    items.push(item);
                } else {
                    items.insert(index, item);
                }
                true
            }
            _ => false,
        }
    }

    pub fn replace_item_via_ptr(&mut self, target: *const CJson, replacement: CJson) -> bool {
        match self {
            Self::Array(items) => {
                if let Some(index) = items
                    .iter()
                    .position(|item| std::ptr::eq(item as *const CJson, target))
                {
                    items[index] = replacement;
                    true
                } else {
                    false
                }
            }
            Self::Object(entries) => {
                if let Some(index) = entries
                    .iter()
                    .position(|entry| std::ptr::eq(&entry.value as *const CJson, target))
                {
                    entries[index].value = replacement;
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    pub fn replace_item_in_array(&mut self, index: usize, replacement: CJson) -> bool {
        match self {
            Self::Array(items) if index < items.len() => {
                items[index] = replacement;
                true
            }
            _ => false,
        }
    }

    pub fn replace_item_in_object(&mut self, key: &str, replacement: CJson) -> bool {
        self.replace_item_in_object_impl(key, replacement, false)
    }

    pub fn replace_item_in_object_case_sensitive(
        &mut self,
        key: &str,
        replacement: CJson,
    ) -> bool {
        self.replace_item_in_object_impl(key, replacement, true)
    }

    pub fn duplicate(&self, recurse: bool) -> Self {
        if recurse {
            return self.clone();
        }

        match self {
            Self::Array(_) => Self::Array(Vec::new()),
            Self::Object(_) => Self::Object(Vec::new()),
            other => other.clone(),
        }
    }

    pub fn compare(&self, other: &Self, case_sensitive: bool) -> bool {
        use CJson::*;

        match (self, other) {
            (Invalid, _) | (_, Invalid) => false,
            (Null, Null) => true,
            (Bool(a), Bool(b)) => a == b,
            (Number(a), Number(b)) => compare_numbers(*a, *b),
            (String(a), String(b)) | (Raw(a), Raw(b)) => a == b,
            (Array(a), Array(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|(left, right)| left.compare(right, case_sensitive))
            }
            (Object(a), Object(b)) => {
                a.iter().all(|left| {
                    find_entry(b, &left.key, case_sensitive)
                        .map(|right| left.value.compare(&right.value, case_sensitive))
                        .unwrap_or(false)
                }) && b.iter().all(|right| {
                    find_entry(a, &right.key, case_sensitive)
                        .map(|left| right.value.compare(&left.value, case_sensitive))
                        .unwrap_or(false)
                })
            }
            _ => false,
        }
    }

    pub fn set_number(&mut self, value: f64) -> Option<f64> {
        match self {
            Self::Number(number) => {
                *number = value;
                Some(*number)
            }
            _ => None,
        }
    }

    pub fn set_bool(&mut self, value: bool) -> Option<bool> {
        match self {
            Self::Bool(current) => {
                *current = value;
                Some(*current)
            }
            _ => None,
        }
    }

    pub fn set_string<S: Into<String>>(&mut self, value: S) -> Option<&str> {
        match self {
            Self::String(current) => {
                *current = value.into();
                Some(current.as_str())
            }
            _ => None,
        }
    }

    fn find_object_entry(&self, key: &str, case_sensitive: bool) -> Option<&CJsonEntry> {
        match self {
            Self::Object(entries) => find_entry(entries, key, case_sensitive),
            _ => None,
        }
    }

    fn find_object_entry_index(&self, key: &str, case_sensitive: bool) -> Option<usize> {
        match self {
            Self::Object(entries) => entries.iter().position(|entry| {
                if case_sensitive {
                    entry.key == key
                } else {
                    entry.key.eq_ignore_ascii_case(key)
                }
            }),
            _ => None,
        }
    }

    fn detach_item_from_object_impl(&mut self, key: &str, case_sensitive: bool) -> Option<CJson> {
        let index = self.find_object_entry_index(key, case_sensitive)?;
        match self {
            Self::Object(entries) => Some(entries.remove(index).value),
            _ => None,
        }
    }

    fn replace_item_in_object_impl(
        &mut self,
        key: &str,
        replacement: CJson,
        case_sensitive: bool,
    ) -> bool {
        let index = match self.find_object_entry_index(key, case_sensitive) {
            Some(index) => index,
            None => return false,
        };

        match self {
            Self::Object(entries) => {
                entries[index] = CJsonEntry::new(key, replacement);
                true
            }
            _ => false,
        }
    }
}

impl From<bool> for CJson {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i32> for CJson {
    fn from(value: i32) -> Self {
        Self::Number(value as f64)
    }
}

impl From<i64> for CJson {
    fn from(value: i64) -> Self {
        Self::Number(value as f64)
    }
}

impl From<f64> for CJson {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<String> for CJson {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for CJson {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

pub fn version() -> &'static str {
    VERSION
}

pub fn parse(input: &str) -> Result<CJson, Error> {
    CJson::parse(input)
}

pub fn parse_with_length(input: &[u8], buffer_length: usize) -> Result<ParseOutput, Error> {
    parse_bytes_with_length(input, buffer_length)
}

pub fn parse_with_options(input: &[u8], options: ParseOptions) -> Result<ParseOutput, Error> {
    parser::parse_bytes_with_options(input, options)
}

pub fn print(item: &CJson) -> Result<String, PrintError> {
    item.print()
}

pub fn print_unformatted(item: &CJson) -> Result<String, PrintError> {
    item.print_unformatted()
}

pub fn print_buffered(
    item: &CJson,
    prebuffer: usize,
    formatted: bool,
) -> Result<String, PrintError> {
    item.print_buffered(prebuffer, formatted)
}

pub fn print_preallocated(
    item: &CJson,
    buffer: &mut [u8],
    formatted: bool,
) -> Result<usize, PrintError> {
    item.print_preallocated(buffer, formatted)
}

pub fn compare(a: &CJson, b: &CJson, case_sensitive: bool) -> bool {
    a.compare(b, case_sensitive)
}

pub fn minify(json: &str) -> String {
    let mut output = String::with_capacity(json.len());
    let mut chars = json.chars().peekable();

    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' | '\r' | '\n' => {}
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut previous = '\0';
                for next in chars.by_ref() {
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            '"' => {
                output.push('"');
                while let Some(next) = chars.next() {
                    output.push(next);
                    if next == '\\' {
                        if let Some(escaped) = chars.next() {
                            output.push(escaped);
                        }
                        continue;
                    }
                    if next == '"' {
                        break;
                    }
                }
            }
            _ => output.push(ch),
        }
    }

    output
}

pub fn create_null() -> CJson {
    CJson::null()
}

pub fn create_true() -> CJson {
    CJson::bool(true)
}

pub fn create_false() -> CJson {
    CJson::bool(false)
}

pub fn create_bool(value: bool) -> CJson {
    CJson::bool(value)
}

pub fn create_number(value: f64) -> CJson {
    CJson::number(value)
}

pub fn create_string<S: Into<String>>(value: S) -> CJson {
    CJson::string(value)
}

pub fn create_string_reference<S: Into<String>>(value: S) -> CJson {
    CJson::string_reference(value)
}

pub fn create_raw<S: Into<String>>(value: S) -> CJson {
    CJson::raw(value)
}

pub fn create_array() -> CJson {
    CJson::array()
}

pub fn create_object() -> CJson {
    CJson::object()
}

pub fn create_object_reference(value: &CJson) -> Option<CJson> {
    CJson::object_reference(value)
}

pub fn create_array_reference(value: &CJson) -> Option<CJson> {
    CJson::array_reference(value)
}

pub fn create_int_array(values: &[i32]) -> CJson {
    CJson::Array(values.iter().copied().map(CJson::from).collect())
}

pub fn create_float_array(values: &[f32]) -> CJson {
    CJson::Array(values.iter().map(|value| CJson::Number((*value).into())).collect())
}

pub fn create_double_array(values: &[f64]) -> CJson {
    CJson::Array(values.iter().copied().map(CJson::Number).collect())
}

pub fn create_string_array<S: AsRef<str>>(values: &[S]) -> CJson {
    CJson::Array(
        values
            .iter()
            .map(|value| CJson::String(value.as_ref().to_owned()))
            .collect(),
    )
}

pub(crate) fn parse_bytes_with_length(
    input: &[u8],
    buffer_length: usize,
) -> Result<ParseOutput, Error> {
    parser::parse_bytes_with_options(
        &input[..input.len().min(buffer_length)],
        ParseOptions::default(),
    )
}

pub(crate) fn make_error(input: &[u8], offset: usize, kind: ErrorKind) -> Error {
    let clamped = offset.min(input.len());
    let mut line = 1usize;
    let mut column = 1usize;

    for &byte in &input[..clamped] {
        if byte == b'\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }

    Error {
        kind,
        offset: clamped,
        line,
        column,
    }
}

pub(crate) fn saturated_i32(value: f64) -> i32 {
    if value.is_nan() {
        0
    } else if value >= i32::MAX as f64 {
        i32::MAX
    } else if value <= i32::MIN as f64 {
        i32::MIN
    } else {
        value as i32
    }
}

pub(crate) fn compare_numbers(a: f64, b: f64) -> bool {
    let max = a.abs().max(b.abs());
    (a - b).abs() <= max * f64::EPSILON
}

fn find_entry<'a>(
    entries: &'a [CJsonEntry],
    key: &str,
    case_sensitive: bool,
) -> Option<&'a CJsonEntry> {
    entries.iter().find(|entry| {
        if case_sensitive {
            entry.key == key
        } else {
            entry.key.eq_ignore_ascii_case(key)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shallow_duplicate_drops_children() {
        let value = CJson::Array(vec![CJson::Number(1.0)]);
        assert_eq!(value.duplicate(false), CJson::Array(Vec::new()));
    }

    #[test]
    fn minify_preserves_strings() {
        let input = "\"this is a string \\\" \\t bla\"";
        assert_eq!(minify(input), input);
    }

    #[test]
    fn compare_numbers_uses_relative_epsilon() {
        let left = CJson::Number(1e100);
        let right = CJson::Number(10e99);
        assert!(left.compare(&right, true));
    }
}
