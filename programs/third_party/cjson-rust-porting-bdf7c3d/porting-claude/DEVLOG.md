# LLM-Assisted Porting: DEVLOG

## Summary

- **Source**: cJSON 1.7.19 (`cJSON.c` + `cJSON.h`, ~3200 LOC C)
- **Target**: `cjson-safe` Rust library
- **Total Rust LOC**: 2218 (lib.rs: 1228, parser.rs: 648, printer.rs: 342)
- **Tests**: 95 (92 original + 3 post-fuzzing regression, all passing)
- **Clippy warnings**: 0
- **Unsafe blocks**: 0
- **Build/test iterations**: 2 (initial build succeeded; 1 test fix for test6 being HTML not JSON; 4 clippy lint fixes)

## Design Decisions

### Data Model

Chose an enum-based representation instead of cJSON's linked-list tree with integer type flags:

```rust
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
    Raw(String),
}
```

**Rationale**: This is the idiomatic Rust approach. Each variant carries exactly the data it needs, making type-confusion bugs impossible at compile time. The C version uses a `type` integer field with nullable `valuestring`/`valuedouble` fields, which allows type-confused states that Rust's type system eliminates entirely.

`Object` uses `Vec<(String, JsonValue)>` instead of `HashMap` to preserve insertion order (matching cJSON's linked-list behavior) and to support duplicate keys (which JSON technically allows).

### Module Structure

- **`lib.rs`** — Public types (`JsonValue`, `Error`), all public API methods (type checking, value access, tree query, tree mutation, convenience constructors, comparison, minify, iteration), and comprehensive tests.
- **`parser.rs`** — Recursive descent JSON parser with `ParseBuffer` abstraction.
- **`printer.rs`** — JSON serializer with formatted (tabs, matching cJSON output) and compact modes.

### Error Handling

Used `Result<JsonValue, Error>` instead of C's NULL-return-plus-global-error-pointer. The `Error::ParseError` variant includes both position and message, providing better diagnostics than cJSON's global error pointer.

### Memory Management

Entirely handled by Rust's ownership system. No manual allocation/deallocation, no reference counting, no `cJSON_Delete` equivalent needed. `Clone` replaces `cJSON_Duplicate`. `Drop` is automatic.

### Comparison

Implemented both `PartialEq` (case-sensitive, used for `==`) and a `compare()` method with a `case_sensitive` parameter, matching cJSON's `cJSON_Compare` which supports both modes.

## Difficulties Encountered

1. **test6 is HTML, not JSON**: The original cJSON test suite includes `test6` which is an HTML error page. cJSON's parser returns NULL for this (valid behavior). Initially wrote the test to expect successful parsing; fixed to expect parse error.

2. **Number formatting**: cJSON uses C's `sprintf` with `%d` for integers and `%1.15g`/`%1.17g` for floats. Replicated this behavior in Rust: integers print without decimal points, floats use a custom `format_g` function that matches C's `%g` behavior (shortest representation, no trailing zeros, fixed notation when exponent is small).

3. **cJSON's output format**: cJSON uses tabs (not spaces) for indentation and `:\t` (colon-tab) as key-value separator. Arrays are printed inline (no newlines between elements, just `, ` in formatted mode). This differs from most JSON formatters and required careful implementation to match byte-for-byte.

4. **UTF-16 surrogate pairs**: cJSON parses `\uXXXX` escapes including surrogate pairs. Implemented the same logic: detect high surrogate (0xD800-0xDBFF), expect `\uXXXX` low surrogate, combine into Unicode codepoint, encode as Rust `char`.

## API Coverage

All major cJSON API categories are implemented:

| Category | cJSON functions | Rust equivalents |
|---|---|---|
| Parsing | `cJSON_Parse`, `cJSON_ParseWithOpts` | `JsonValue::parse()`, `parse_with_opts()` |
| Printing | `cJSON_Print`, `cJSON_PrintUnformatted` | `.print()`, `.print_unformatted()`, `Display` |
| Type checking | `cJSON_IsNull`, `cJSON_IsString`, etc. | `.is_null()`, `.is_string()`, etc. |
| Value access | `cJSON_GetStringValue`, `cJSON_GetNumberValue` | `.as_str()`, `.as_f64()`, `.as_bool()` |
| Tree query | `cJSON_GetArrayItem`, `cJSON_GetObjectItem` | `.get_array_item()`, `.get_item()`, `.get_item_case_sensitive()` |
| Tree mutation | `cJSON_AddItemToArray`, `cJSON_DetachItemFromArray`, etc. | `.add_item_to_array()`, `.detach_item_from_array()`, etc. |
| Constructors | `cJSON_CreateNull`, `cJSON_CreateNumber`, etc. | `JsonValue::create_null()`, `JsonValue::Null`, etc. |
| Array constructors | `cJSON_CreateIntArray`, `cJSON_CreateStringArray` | `JsonValue::from_int_array()`, `from_string_array()` |
| Convenience | `cJSON_AddStringToObject`, etc. | `.add_string_to_object()`, etc. |
| Comparison | `cJSON_Compare` | `.compare()`, `PartialEq` |
| Duplication | `cJSON_Duplicate` | `Clone` trait |
| Minify | `cJSON_Minify` | `minify()` function |
| Iteration | `cJSON_ArrayForEach` macro | `.iter()` method returning `JsonIter` |

### Intentionally Omitted

- `cJSON_InitHooks` (custom allocator hooks) — not meaningful in Rust; allocator is handled by the global allocator
- `cJSON_GetErrorPtr` (global error pointer) — replaced by `Result<T, Error>` with position info
- `cJSON_CreateStringReference`, `cJSON_CreateObjectReference`, `cJSON_CreateArrayReference` — reference types that avoid freeing memory; not needed in Rust since ownership semantics handle this
- `cJSON_PrintPreallocated`, `cJSON_PrintBuffered` — low-level buffer management; Rust's `String` handles growing automatically
- `cJSON_SetNumberHelper`, `cJSON_SetValuestring` — direct field mutation; in Rust, replace the enum variant instead
- `cJSON_malloc`, `cJSON_free` — internal allocator wrappers; not applicable

## Test Coverage

95 tests (92 original + 3 post-fuzzing regression) organized into:

- **Parser unit tests** (25): null, true, false, integers, negative numbers, scientific notation, strings, escape sequences, unicode escapes, surrogate pairs, empty containers, nested structures, whitespace, BOM, error cases
- **Printer unit tests** (16): all value types, formatted vs compact, string escaping, control characters, NaN/Infinity handling
- **API unit tests** (30): type checking, value access, array/object access, tree mutation (add/insert/replace/detach/delete), convenience constructors, array factories, comparison (case-sensitive and insensitive), clone/duplicate, minify, iteration, Display trait, error display
- **Round-trip tests** (7): parse-print-parse for null, booleans, numbers, strings, complex structures, formatted output
- **Edge case tests** (6): deep nesting, nesting limit, large numbers, negative zero, empty containers, wrong-type mutations
- **Integration tests** (10): all original cJSON test files (test1-test11), including byte-exact output matching against `.expected` files where available, and invalid input rejection (test6 = HTML)
