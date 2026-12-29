# cJSON Porting Devlog

## Initial Design Decisions

**Date**: 2026-03-27

### Data Model

Instead of a pointer-based linked list with type integers like cJSON, I'm using an idiomatic Rust enum:

```rust
pub enum Value {
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(HashMap<String, Value>),
}
```

This provides:
- Type safety (impossible to have wrong type)
- No manual memory management
- Natural destructuring with pattern matching
- Compact single allocation for arrays/objects vs linked lists

### Error Handling

Custom `Error` enum with `Result<T, E>`:
- ParseError with position information
- TypeError for wrong type access
- IndexOutOfBounds for array access
- KeyNotFound for missing keys

### Module Structure

- `lib.rs` - Public API, types, errors, convenience methods
- `parser.rs` - Recursive descent parser
- `printer.rs` - JSON serialization (formatted and compact)

### Not Implementing

- `cJSON_InitHooks` - Rust doesn't need custom allocators
- `cJSON_IsReference`, `cJSON_Create*Reference` - No manual memory management
- `cJSON_Minify` - Out of scope
- `cJSON_Utils.c` - Out of scope per instructions

## Build Process

### Iterations
1. Initial: Type definitions, parser, printer
2. Build fixes: Character escapes, HashMap key access, number formatting
3. Clippy fixes: `is_some_and` improvements, range checks, unused code removal
4. Tests: Unit tests, integration tests with original test files

### Issues Encountered
- `\f` escape not recognized in Rust (used `\u{000C}`)
- `'\x80'` invalid character literal (used `'\u{80}'`)
- No `%g` format in Rust (used precision-based formatting)
- Cannot derive Hash on enum with f64 or HashMap (removed Hash derive)

## Final Statistics

**Lines of Code:**
- lib.rs: 401 lines
- parser.rs: 619 lines
- printer.rs: 325 lines
- tests/integration.rs: 121 lines
- **Total: 1,466 lines**

**Tests:**
- Unit tests: 40 tests (parser, printer, lib)
- Integration tests: 11 tests (test1-11 from original suite)
- Doctests: 2 tests
- **Total: 53 tests**

**All tests passing, zero clippy warnings.**

## API Summary

### Parsing
- `parse(input: &str) -> Result<Value, Error>`
- `parse_opts(input: &str, require_null_terminated: bool) -> Result<Value, Error>`

### Serialization
- `print(value: &Value) -> String` (formatted)
- `print_unformatted(value: &Value) -> String` (compact)

### Constructors
- `null()`, `boolean(bool)`, `number(f64)`, `string(...)`
- `array()`, `array_from_slice(...)`, `array_from_vec(...)`
- `object()`, `object_from_pairs(...)`

### Type Checking
- `is_null()`, `is_boolean()`, `is_number()`, `is_string()`, `is_array()`, `is_object()`
- `as_bool()`, `as_f64()`, `as_str()`, `as_array()`, `as_object()`

### Access
- `get_array_item(index: usize) -> Result<&Value, Error>`
- `get_array_size() -> Option<usize>`
- `get_object_item(key: &str) -> Result<&Value, Error>` (case-insensitive)
- `get_object_item_cs(key: &str) -> Result<&Value, Error>` (case-sensitive)
- `has_object_item(obj, key)` / `has_object_item_cs(obj, key)`

### Utilities
- `compare(a, b, case_sensitive) -> bool` - Recursive equality
- `duplicate(value: &Value) -> Value` - Clone value
