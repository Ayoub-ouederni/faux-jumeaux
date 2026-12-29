# cJSON → Rust Porting DevLog

## Overview

Ported the core cJSON library (`original/cJSON.c` and `original/cJSON.h`) to
idiomatic, safe Rust in the `porting-kimi` Cargo workspace.

## Major Design Decisions

### Data Model

Replaced cJSON's linked-list/tree-with-type-flag structure with a Rust enum:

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

- Each JSON type is a distinct variant carrying its data, eliminating the
  type-confusion bugs possible with cJSON's integer `type` field.
- Arrays and objects use `Vec` to preserve insertion order, matching cJSON's
  linked-list semantics.
- `Raw` preserves cJSON's ability to embed verbatim JSON fragments.

### Module Structure

- `src/lib.rs` — public API, `Value`, `Error`, convenience helpers, comparison,
  and minify.
- `src/parser.rs` — recursive-descent parser with nesting limits, BOM handling,
  Unicode escapes, and surrogate-pair support.
- `src/printer.rs` — formatted (tab-indented) and compact serializers.
- `tests/integration_tests.rs` — integration tests against the original cJSON
  test inputs.

### Error Handling

Parsing returns `Result<Value, Error>` with a custom `Error` enum carrying
byte positions for syntax, invalid escapes, invalid Unicode, invalid numbers,
trailing data, and too-deep nesting.

### Number Formatting

The trickiest part of the port was matching cJSON's `%1.15g` number output:

- Integer-valued doubles that fit in `i32` print as integers (e.g. `42`).
- Values with exponent in `[-4, 15)` print in plain decimal using Rust's
  shortest round-trip `Display` formatting.
- Values outside that range print in scientific notation with 15 significant
  figures; if parsing the result back does not recover the original `f64`,
  17 significant figures are used instead, mirroring cJSON's round-trip check.
- `NaN` and infinities print as `null`, matching cJSON.

### String Parsing

Strings are parsed by copying contiguous literal chunks (preserving valid UTF-8)
and expanding escape sequences (`\n`, `\uXXXX`, surrogate pairs) into the output.
This matches cJSON's byte-oriented copying while remaining UTF-8 safe.

## Difficulties Encountered

1. **cJSON number formatting** — Rust's default float `Display` never uses
   scientific notation, while cJSON uses `%g` rules. Resolved by computing the
   decimal exponent and selecting plain/ scientific formatting explicitly.

2. **UTF-8 in strings** — cJSON copies raw bytes, but Rust's `&str` is UTF-8.
   Processing one byte at a time with `ch as char` would corrupt multi-byte
   characters. Resolved by copying contiguous slices of the source string for
   literal runs and only expanding escape sequences individually.

3. **Formatted output spacing** — cJSON's compact output has no spaces after
   commas or colons; formatted output uses tabs between key/value and indents
   nested containers. Verified against all `.expected` files in
   `original/tests/inputs/`.

## Build/Test Iterations

Approximately 8–10 `cargo build` / `cargo test` / `cargo clippy` iterations were
needed to converge on the final implementation, with the main iterations focused
on number formatting and formatted output spacing.

Final verification:

```text
cargo test      -> 32 tests passed (15 unit + 17 integration)
cargo clippy --all-targets -> 0 warnings, 0 errors
```

## Final Summary

| Metric                 | Value |
|------------------------|-------|
| Source files           | 3 (`lib.rs`, `parser.rs`, `printer.rs`) |
| Test files             | 1 integration + inline unit tests |
| Total LOC              | ~1625 |
| Unit tests             | 15 |
| Integration tests      | 17 |
| Total tests            | 32 |
| `unsafe` blocks        | 0 |
| Clippy warnings        | 0 |

## Remaining Notes

- `cJSON_Utils.c`/`cJSON_Utils.h` were intentionally not ported, per scope.
- Reference-ownership helpers (`cJSON_CreateStringReference`, etc.) are not
  modeled because Rust's ownership model removes the need for manual reference
  flags; users can share values via `Clone` or `Rc` as appropriate.
- The port passes all original cJSON example inputs (test1–test11) and produces
  bit-identical formatted output to the provided `.expected` files.
