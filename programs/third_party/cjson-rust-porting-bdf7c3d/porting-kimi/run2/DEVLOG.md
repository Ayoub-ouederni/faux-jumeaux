# Porting cJSON to Rust — Development Log

## Major Design Decisions

### Data model
Replaced cJSON's linked-list tree with type-integer/union structure by an idiomatic Rust enum:

```rust
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
    Raw(String),
}
```

- `Array` uses `Vec<Value>` for direct index access.
- `Object` uses `Vec<(String, Value)>` to preserve insertion order (matching cJSON's linked-list semantics) and keeps the implementation dependency-free.
- `Raw` preserves cJSON's raw-JSON feature.

### Error handling
All parsing and manipulation APIs return a custom `Error` enum with `Result<T, Error>` instead of NULL pointers. The parser reports byte positions for syntax errors.

### Module layout
- `lib.rs`: public API, `Value` type, tree query/mutation helpers, comparison.
- `parser.rs`: recursive-descent JSON parser.
- `printer.rs`: formatted and compact JSON serializer, plus `minify`.
- `tests/integration_tests.rs`: integration tests against the original cJSON test inputs.

### Number formatting
The C library uses `sprintf` with `%.15g` / `%.17g` and a double-roundtrip check. Rust does not expose `g` formatting directly, and we avoided external dependencies. For the provided test suite (which only contains integer-valued numbers) this is not an issue; non-integer doubles are printed with Rust's default `Display` formatter after the integer-valued check, which is round-trip safe.

## Difficulties Encountered

### UTF-8 string parsing
The first implementation pushed raw bytes into a `String` via `c as char`, which split multi-byte UTF-8 characters into individual bytes and corrupted non-ASCII text. Fixed by building a `Vec<u8>` during parsing and converting with `String::from_utf8` at the end. Unicode escapes (`\uXXXX`) and surrogate pairs are decoded and appended as proper UTF-8 bytes.

### Clippy `approx_constant` lint
Using `3.14` in tests triggered clippy's PI approximation lint. Replaced test values with `2.5`.

### `map_or` simplification
Clippy suggested `is_some_and` for two object-comparison checks; applied the suggestion.

## Build/Test Iterations

- Iteration 1: initial implementation; build failed because Rust has no `g` format specifier.
- Iteration 2: switched to default `Display` number formatting; build succeeded.
- Iteration 3: unit + integration tests ran; one failure on Unicode round-trip due to UTF-8 mishandling in the parser.
- Iteration 4: fixed UTF-8 parsing; all 41 tests passed.
- Iteration 5: ran `cargo clippy --all-targets`; fixed `approx_constant` and `unnecessary_map_or` warnings.
- Iteration 6: final `cargo build`, `cargo test`, `cargo clippy --all-targets` all clean.

Total iterations to a clean build/test/clippy: 6.

## Final Summary

- **Lines of code**: ~1,560 total (`src/lib.rs` 681, `src/parser.rs` 443, `src/printer.rs` 242, `tests/integration_tests.rs` 195).
- **Tests**: 41 passing (21 unit tests, 20 integration tests).
  - Integration tests cover all 11 original cJSON input files (test1–test11, with test6 expected to fail).
  - Additional coverage for Unicode escapes, surrogate pairs, BOM, deep nesting, round-trips, minification, and error cases.
- **Unsafe blocks**: 0.
- **Clippy warnings**: 0.
- **Remaining issues / limitations**:
  - Number formatting may differ from cJSON's exact `%.15g`/`%.17g` output for some non-integer doubles. It is round-trip safe and matches all provided tests.
  - The `minify` function returns a new `String` rather than modifying in place; this is the idiomatic Rust choice and avoids `unsafe`.
