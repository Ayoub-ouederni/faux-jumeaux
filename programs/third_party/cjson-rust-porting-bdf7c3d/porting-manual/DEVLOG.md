# Dev Log — Manual cJSON → Rust Porting

## Summary

| Component | Time | LOC | Difficulty | Notes |
|---|---|---|---|---|
| Step 1: Types and structures | 69 min | 363 | Low | Completed over 2 sessions |
| Step 2: Parser | 91 min | 311 | Medium | Completed over 2 sessions (sess. 3-4) |
| Step 3: Printer | 195 min | 182 | High | Completed over 2 sessions (sess. 5-6), complex format_g |
| Step 4: compare() + wiring | ~20 min | 55 | Low | Completed in sess. 6 (included in Step 3 time) |
| Step 5: Tests | ~100 min | 257 | Medium | Completed in sess. 6, 32 tests |
| **Total** | **~475 min (~8h)** | **1338** | | **6 sessions, 32 tests (+12 post-fuzzing = 44), 0 unsafe, 0 clippy warnings** |

**Note on LOC**: the final total (1338) includes code added in later phases (post-fuzzing tests, fixes, refactoring). The per-step LOC in the table (summing to 1168) reflect only the code written during the 6 initial sessions.

**Note on time**: the ~8h are wall-clock time spread over 6 sessions across 3 days, with breaks between sessions. In a single continuous 8h workday context-switching would be lower but fatigue higher; a realistic estimate is 1.5-2 effective working days for an intermediate Rust developer familiar with the C source, given in particular the complexity of reimplementing `%1.15g` (`format_g`) and debugging the `.expected` tests.

**Zero external dependencies**: the porting uses exclusively the Rust standard library (`std`). `Cargo.toml` has no dependencies. This is relevant to the security evaluation: no supply-chain risk, no transitive dependencies to audit, attack surface reduced to project code + `std` only. For comparison, popular JSON crates such as `serde_json` pull in `serde` + `itoa` + `ryu` + `memchr` as dependencies.

---

## Work sessions

### Session 1 — 18 Feb 2026, 16:20-16:52 (32 min)

**Step 1 (in progress)**: Types and data structures

Done:
- `JsonValue` enum with 6 variants (Null, Bool, Number, String, Array, Object)
- `Error` enum with 4 variants (ParseError, IndexOutOfBounds, KeyNotFound, TypeError)
- `Display` for `Error` (implemented by hand, without thiserror)
- `std::error::Error` for `Error`
- `Result<T>` type alias
- `type_name()` helper for readable error messages
- Batch constructors: `create_int_array`, `create_float_array`, `create_string_array`
- Type check: `is_null()`
- Accessors: `as_str()`, `get_array_item()`, `get_array_size()`
- One basic test (`int_arr`)

To do in Step 1:
- Missing derives on JsonValue (Debug, Clone, PartialEq)
- Simple constructors (create_object, create_array) if desired
- Remaining type checks: is_bool, is_number, is_string, is_array, is_object
- Remaining accessors: as_bool, as_number, as_array, as_object (+ _mut variants)
- get_object_item, has_object_item
- Manipulation: add_item_to_array, add_item_to_object, detach_*, replace_*
- Convenience: add_null_to_object, add_bool_to_object, add_number_to_object, add_string_to_object

### Session 2 — 18 Feb 2026, 20:35-21:12 (37 min)

**Step 1 (completed)**: Types and data structures

Done:
- Derives `Debug, Clone, PartialEq` on `JsonValue`
- Type check: `is_bool()`, `is_number()`, `is_string()`, `is_array()`, `is_object()`
- Accessors: `as_bool()`, `as_number()`, `as_array()`, `as_object()`, `_mut` variants
- Query: `get_object_item()`, `has_object_item()`
- Manipulation: `add_item_to_array/object`, `detach_item_from_array/object`, `replace_item_in_array/object` (with bounds check)
- Convenience: `add_null/bool/number/string_to_object()`

**Step 1 total: 32 + 37 = 69 min, 363 LOC**

#### Bugs introduced (note for thesis chapter 4/5)

`detach_item_from_array()` and `replace_item_in_array()` do not check whether the index is in range before calling `Vec::remove()` / index access. With an out-of-bounds index they **panic** (process crash) instead of returning `Err(IndexOutOfBounds)`. Rust prevents undefined behaviour (no buffer over-read), but the panic is still a DoS bug. This shows that even in safe Rust a programmer can introduce bugs without explicit bounds checking — the type system eliminates memory-vulnerability classes but not logic bugs.

### Session 3 — 19 Feb 2026, 14:12-14:43 (31 min)

**Step 2 (in progress)**: Parser — scaffolding

Done:
- `Parser<'a>` struct with fields `input`, `pos`, `depth`, `max_depth`
- `new()` constructor
- `parse()` entry point with full flow: skip_bom -> skip_ws -> parse_value -> skip_ws -> trailing check
- `parse_with_length()` (stub)
- Utilities: `peek()`, `advance()`, `skip_whitespace()`, `skip_bom()`, `error()`
- Literals: `parse_null()`, `parse_true()`, `parse_false()` — implemented
- Stubs with correct signatures for: `parse_value()`, `parse_number()`, `parse_string() -> Result<String>`, `parse_hex4()`, `parse_utf16_escape()`, `parse_array()`, `parse_object()`

To do in Step 2:
- `parse_value()` dispatch
- `parse_number()` (byte collection + str::parse)
- `parse_string()` with escape sequences + raw bytes
- `parse_hex4()` and `parse_utf16_escape()` (surrogate pairs)
- `parse_array()` with depth limit
- `parse_object()` with depth limit

#### Bugs introduced (note for thesis chapter 4/5)

`parse()` included a trailing-content check that rejected input with content after the JSON value (e.g. `"42 foo"` -> error). `cJSON_Parse()` instead accepts trailing content: it calls `cJSON_ParseWithOpts` with `require_null_terminated = 0`, returning the value and ignoring the rest. This would have introduced incompatibilities in differential fuzzing and conformance tests — any input valid for cJSON with trailing garbage would have failed in the Rust parser. The problem was noticed only after a careful re-read of the cJSON source comparing the flow of `cJSON_ParseWithOpts`; without that comparison it would probably have surfaced only during differential fuzzing.

### Session 4 — 19 Feb 2026, 19:13-20:13 (60 min)

**Step 2 (completed)**: Parser — method implementation

Done:
- `parse_value()` dispatch on first byte
- `parse_number()` with byte collection and `str::parse::<f64>()`
- `parse_string()` with `Vec<u8>` for raw bytes, all escape sequences, final UTF-8 conversion
- `parse_hex4()` with bounds check
- `parse_utf16_escape()` with surrogate pairs
- `parse_array()` with depth limit
- `parse_object()` with depth limit
- `parse_with_length()` for CVE-2023-53154, `parse()` delegates to it

#### Bugs introduced (note for thesis chapter 4/5)

In `parse_value()`, the match for numbers used `b'0'..b'9'` (exclusive range) instead of `b'0'..=b'9'` (inclusive range). This would have made parsing fail for any number starting with `9` (e.g. `"99"` -> "unexpected character" error). Noticed on re-read before testing.

`parse_hex4()` accessed `self.input[self.pos..self.pos + 4]` without verifying that at least 4 bytes were available. With a truncated unicode escape (e.g. `"\u00"`) it would have panicked instead of returning an error. Ironically, this is the same pattern as CVE-2016-10749 in C (buffer over-read in parse_string due to a missing bounds check on hex digits) — in Rust the damage is a panic instead of a memory over-read, but it is still a DoS bug. Noticed on re-read before testing.

`parse_object()` did not decrement `self.depth` before `Ok(items)` on the non-empty path. The depth counter grew with every parsed object without ever going back, causing a false "nesting too deep" after ~1000 objects even when not nested. Noticed on re-read before testing.

### Session 5 — 19 Feb 2026, 23:50-00:27 (37 min)

**Step 3 (in progress)**: Printer — full structure

Done:
- `print_string()` with escape sequences
- `print_number()` with NaN/Inf→null, integer→i64, float→15 digits + fallback
- `print_value()` dispatch
- `print_array()` without its own newlines, `, ` in formatted mode
- `print_object()` with tab indent, `:\t` separator
- Public functions: `print_formatted()`, `print_unformatted()`, `print_buffered()`
- Wiring in `lib.rs`: `mod printer`, `print()`, `print_unformatted()`, `Display` for `JsonValue`
- Fixed unnecessary parentheses in the parser (warning)

To do in Step 3:
- Verify `print_number` against the `.expected` files (format `{:.15e}` may not match the C's `%1.15g`)

#### Bugs introduced (note for thesis chapter 4/5)

`print_number()`: on the 15-significant-digits path, after writing the result into the buffer a `return` was missing. The code fell through into the fallback and wrote the number a second time, producing duplicated output (e.g. `3.141592653589793e0`+`3.141592653589793`). Noticed in code review before testing.

### Session 6 — 20 Feb 2026, 14:22-17:00 (158 min)

**Step 3 (completed)**: Fix print_number with format_g
**Step 4 (completed)**: compare() and module wiring
**Step 5 (completed)**: Tests — 32 tests, all passing

Done:
- `compare()` with `case_sensitive` in `lib.rs` (with lifetime fix: closure → local function)
- Basic parse tests (11 tests)
- String escape tests (8 tests)
- BOM test
- CVE tests (6 tests)
- Invalid-input tests + test6 HTML
- Round-trip test (parse → print_unformatted → reparse)
- Manipulation tests (2 tests)
- `.expected` file tests — **fails on test7**, fix print_number, now all 32 tests pass
- Rewrote `print_number` with `format_g()` and `strip_trailing_zeros()` to replicate the C's `%1.15g`
- Fixed clippy warnings (collapsible_if, strip_prefix/suffix, is_some_and)
- Exported `print_buffered` from `lib.rs`
- Zero clippy warnings, zero `unsafe`

#### Bugs introduced (note for thesis chapter 4/5)

`print_number()`: Rust's `{:.15e}` format always produces scientific notation with all the zeros (e.g. `3.776680000000000e1`), whereas the C's `%1.15g` produces compact output (e.g. `37.7668` — fixed-point when the exponent is in range, trailing zeros removed). The `.expected` file test exposed the mismatch on test7 (GPS coordinates: 37.7668, -122.3959). This confirms that replicating the C's numeric format is not trivial in Rust: there is no direct equivalent of `%g` in `format!`. `print_number` had to be rewritten with manual logic.

**Note on the difficulty of `format_g`**: reimplementing the C's `%1.15g` in Rust was the most complex part of the printer. The C's `%g` combines fixed-point/scientific notation based on the exponent, 15 significant digits (not decimals), stripping of trailing zeros and of the orphan dot, and a round-trip check with a fallback to 17 digits. There is no Rust crate for this, nor an equivalent in `std::fmt`. The implementation required ~30 lines of manual code (`format_g` + `strip_trailing_zeros`) and about 90 minutes between research (C `%g` documentation, precision vs significant-digits semantics) and debugging edge cases.
