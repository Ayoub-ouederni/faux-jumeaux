# Development Log

## Design Decisions

### Data Structure
- **Mapping `cJSON` struct**: The original C struct mixes list pointers (`next`, `prev`), tree pointers (`child`), and value data (`type`, `valuestring`, `valuedouble`).
- **Rust Enum**: I will use a recursive `enum JsonValue` to represent the data.
  - `Null`
  - `Bool(bool)`
  - `Number(f64)`
  - `String(String)`
  - `Array(Vec<JsonValue>)`
  - `Object(Vec<(String, JsonValue)>)`
- **Object Representation**: I chose `Vec<(String, JsonValue)>` for Objects instead of `HashMap`.
  - **Reason**: `cJSON` is a linked list, so it preserves insertion order. `HashMap` does not. `cJSON` lookups are O(N). `Vec` lookups are O(N). Thus, `Vec` preserves the performance characteristics and semantics (ordering) of the original without bringing in `indexmap`.

### Error Handling
- Using a custom `enum Error` and `Result<T, Error>`.
- Errors will carry context (e.g., "Expected ':' at line X, col Y").
- Updated `Error` to include mutation errors like `ItemNotFound` and `IndexOutOfBounds`.

## Progress
- [x] Analyzed `cJSON.h` and `cJSON.c`.
- [x] Defined `JsonValue` enum.
- [x] Implemented Parser (Recursive descent, Unicode support).
- [x] Implemented Printer (Formatted and Unformatted).
- [x] Ported API functions (Query, Mutation, Comparison, Duplication).
- [x] Added Tests (Unit tests + Integration tests with `original/tests/inputs`).

## Summary
- **LOC**: 782 lines of Rust (lib.rs: 121, parser.rs: 284, printer.rs: 95, value.rs: 250, error.rs: 32).
- **Tests**: 6 (all passing). Verified against `test1` roundtrip and iteration over all `original/tests/inputs`.
- **Formatting**: Matched `cJSON` quirks (tabs, array spacing).
- **Safety**: Pure safe Rust (no `unsafe`).
- **Issues**: None remaining. Passed `cargo clippy`.
