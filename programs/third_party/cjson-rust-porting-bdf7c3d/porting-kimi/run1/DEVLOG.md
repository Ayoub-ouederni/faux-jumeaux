# cJSON → Rust Porting DevLog

## Summary

Ported the core cJSON library (`original/cJSON.c` + `original/cJSON.h`) to
an idiomatic, safe Rust crate in `porting-kimi/`.

- **Library code**: ~1,400 LOC (src/lib.rs, src/parser.rs, src/printer.rs)
- **Integration tests**: 88 LOC (tests/integration_tests.rs)
- **Total tests**: 26 (15 unit tests + 11 integration tests against original inputs)
- **Zero `unsafe` blocks**
- **Zero clippy warnings** (`cargo clippy --all-targets --all-features -- -D warnings`)

## Major Design Decisions

### Data model

Replaced cJSON's tagged linked-list struct with a strongly typed enum:

```rust
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
    Raw(String),
}
```

Rationale:

- Eliminates type confusion bugs (no `type` integer flag).
- `Vec` gives O(1) indexed access and preserves insertion order, matching
  cJSON's behavior for arrays and objects.
- `String` ownership removes all manual allocation/deallocation.

`Number` keeps an `f64` plus a saturated `i32` so that `print()` can emit
integers when the value is integral, exactly like cJSON's `valueint` path.

### Error handling

All fallible operations return `Result<T, Error>`. `Error::Parse` carries the
byte position where parsing failed, replacing cJSON's global error pointer.

### Module structure

- `src/lib.rs` — public API, `Value`, `Number`, `Error`, tree query/manipulation,
  comparison, constructors, and `minify`.
- `src/parser.rs` — recursive-descent parser with BOM/whitespace handling,
  Unicode escapes, surrogate pairs, and nesting-depth limit.
- `src/printer.rs` — formatted and compact serialization.

### API style

Idiomatic Rust methods on `Value` (e.g., `Value::array()`, `value.len()`,
`value.get_object_item("key")`) rather than C-style free functions. All mutation
methods take ownership of inserted values, leveraging Rust's borrow checker.

## Difficulties Encountered

1. **String parsing and UTF-8**
   - First attempt processed input byte-by-byte and converted each byte to a
     `char`, which would break multi-byte UTF-8 sequences.
   - Resolution: copy raw string bytes verbatim between escapes/quotes, then
     validate the final byte sequence as UTF-8. This mirrors cJSON's byte-copy
     behavior and correctly handles UTF-8 literals plus `\uXXXX` surrogate pairs.

2. **Formatted output matching cJSON**
   - cJSON has quirky formatting: arrays are inline with `, ` separators even
     in formatted mode, while objects get newlines and tab indentation.
   - Resolution: implemented the exact layout rules from `print_array` and
     `print_object`, verified against all `.expected` files in
     `original/tests/inputs/`.

3. **Number formatting**
   - cJSON uses `sprintf` with `%.15g` / `%.17g` and locale-specific decimal
     handling. Rust has no direct `%g` equivalent.
   - Resolution: use Rust's default shortest round-trip formatting for
     non-integer floats and explicitly handle NaN/Inf → `null` and integral
     values → integer strings. This matches the reference test outputs.

4. **Clippy strictness**
   - Clippy flagged `-3.14` as an approximate PI constant, a collapsible `if`,
     and an unnecessary `map_or`.
   - Resolution: adjusted test value and applied clippy's suggested rewrites.

## Build/Test Iterations

Approximately 5 build/test iterations:

1. Initial implementation of lib/parser/printer.
2. Fixed compile errors (byte escapes, return types, borrow issues, unused vars).
3. Fixed unit tests (strict null-termination semantics, error positions,
   unformatted array separators).
4. Added integration tests against original cJSON inputs; all passed first time.
5. Clippy cleanup; final green build/test run.

## Verification

```bash
cargo build
cargo test
# 15 unit tests + 11 integration tests passed
cargo clippy --all-targets --all-features -- -D warnings
# clean
```

All 11 original cJSON test inputs (`test1`–`test11`) parse successfully and
reproduce the expected formatted output byte-for-byte, including the invalid
HTML input `test6` which is correctly rejected.

## Remaining Issues

None known. The port covers the requested core API surface: parsing, printing,
tree construction, query/manipulation, comparison, bulk constructors, and
minification.
