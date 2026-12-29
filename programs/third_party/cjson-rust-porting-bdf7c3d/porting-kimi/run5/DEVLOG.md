# cJSON → Rust Porting Log

## Scope

Port the **cJSON core library** (`original/cJSON.c` + `original/cJSON.h`) to
safe, idiomatic Rust in the `porting-kimi/` Cargo crate. `cJSON_Utils` is out
of scope.

## Major Design Decisions

### Data model

cJSON stores everything in a single struct with a type bitmask plus nullable
`valuestring`/`valuedouble` fields. The Rust port uses an enum-based model:

```rust
pub enum Value {
    Null,
    Bool(bool),
    Number(Number),
    String(String),
    Raw(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}
```

- Each JSON type carries its own data, eliminating the type-confusion bugs
  possible with the C bitmask approach.
- `Number` keeps both the `f64` value and a saturated `i32` so that printing
  can reproduce cJSON's "integer when possible" behavior.
- Arrays and objects use `Vec` to preserve insertion order and to allow
  duplicate object keys, matching cJSON's linked-list semantics.

### Module layout

- `src/lib.rs` — public API, `Value`, `Error`, constructors, comparison,
  minify, convenience helpers, and unit tests.
- `src/parser.rs` — recursive-descent parser with position-aware errors.
- `src/printer.rs` — compact and formatted serializers.
- `tests/integration_tests.rs` — integration tests against the original
  `original/tests/inputs/` files.

### Error handling

Parsing returns `Result<Value, Error>` where `Error` carries the byte position
of the failure and a short diagnostic message, replacing cJSON's global error
pointer.

### Number formatting

The trickiest part of matching cJSON byte-for-byte is number serialization.
The implementation follows cJSON's algorithm:

1. `NaN` / infinity → `"null"`.
2. Values equal to their saturated integer representation → integer decimal.
3. Otherwise try C-style `%1.15g` (15 significant digits, trailing zeros
   stripped, scientific for exponents `< -4` or `>= precision`).
4. If parsing the result back does not round-trip within `f64::EPSILON`, fall
   back to `%1.17g`.

Positive scientific exponents are emitted with a `+` sign and two-digit
exponents, matching `sprintf` behavior.

## Difficulties Encountered

1. **Formatted object indentation inside arrays.**  The first implementation
   did not increment depth when descending into an array, so objects nested
   inside arrays were under-indented compared with cJSON output. Fixed by
   passing `depth + 1` from `print_array` to each element.

2. **Clippy lifetime issue in comparison closure.**  A closure that looked up
   object keys had trouble expressing the lifetime relationship between the
   object slice and the returned reference. Extracted the lookup into a named
   helper `find_value` with explicit lifetimes.

3. **Rust scientific notation differs from C.**  Rust's `{:e}` omits the `+`
   sign on positive exponents and may use a single-digit exponent, while C's
   `%g` always prints `e+NN` / `e-NN`. Added explicit exponent formatting to
   match cJSON.

## Build / Test Iterations

Approximately 8–10 `cargo build` / `cargo test` cycles:

- Initial implementation and compile fixes.
- Integration test failures on formatted indentation (fixed depth tracking).
- Empty-object test expectation corrected to cJSON's `{\n}` output.
- Clippy clean-up passes.
- Number-formatter refinement and edge-case unit tests.

Final state:

```text
cargo test        # 27 tests pass (9 unit + 18 integration)
cargo clippy --all-targets  # 0 warnings
```

## Final Summary

- **Source files:** `src/lib.rs`, `src/parser.rs`, `src/printer.rs`
- **Test files:** `tests/integration_tests.rs`, unit tests in `src/lib.rs`
- **Approximate LOC:** ~1,500 total (Rust source + tests)
- **Tests:** 27 (9 unit + 18 integration), all passing
- **Unsafe blocks:** 0
- **External dependencies:** 0
- **Clippy warnings:** 0

### API coverage vs. cJSON

| cJSON category        | Rust equivalent                                  |
| --------------------- | ------------------------------------------------ |
| Parsing               | `parse`, `parse_with_opts`                       |
| Printing              | `Value::print`, `Value::print_unformatted`       |
| Type checks           | `is_null`, `is_bool`, `is_number`, ...           |
| Value access          | `as_bool`, `as_f64`, `as_i32`, `as_str`, ...     |
| Array query/mutation  | `get`, `get_mut`, `add_item`, `insert_item`, ... |
| Object query/mutation | `get_key`, `get_key_mut`, `add_item_to_object`,  |
|                       | `remove_key`, `replace_key`, ...                 |
| Constructors          | `Value::null`, `Value::number`, `int_array`, ... |
| Comparison            | `PartialEq`, `Value::compare` (case-insensitive) |
| Minify                | `porting_kimi::minify`                           |
| Duplicate             | `porting_kimi::duplicate`                        |

### Known limitations / differences

- The port does not expose cJSON's allocator hooks (`cJSON_InitHooks`,
  `cJSON_malloc`, `cJSON_free`). Rust's global allocator is used throughout.
- Reference-style items (`cJSON_IsReference`, `cJSON_StringIsConst`,
  `cJSON_Create*Reference`) are not supported because Rust's ownership model
  makes borrowed graph nodes unsafe without lifetimes.
- `cJSON_PrintPreallocated` and `cJSON_PrintBuffered` are approximated: the
  Rust implementation always allocates the exact required string.
- Object key case-insensitive comparison uses ASCII case folding
  (`eq_ignore_ascii_case`), which matches the C locale behavior of cJSON for
  ASCII keys.
