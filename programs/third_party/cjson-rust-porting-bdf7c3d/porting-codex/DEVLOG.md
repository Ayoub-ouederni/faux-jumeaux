# DEVLOG

## Major design decisions

- Replaced cJSON's tagged linked-list node structure with an idiomatic `CJson` enum.
  - This removes nullable field combinations and makes invalid state much harder to construct accidentally.
- Represented objects as `Vec<CJsonEntry>` instead of a map.
  - This preserves insertion order and allows duplicate keys, which is closer to cJSON semantics than `HashMap`/`BTreeMap`.
- Split the implementation into `src/lib.rs`, `src/parser.rs`, and `src/printer.rs`.
  - `lib.rs` owns the public data model and mutation/query helpers.
  - `parser.rs` implements a recursive-descent parser with parse-end reporting and BOM handling.
  - `printer.rs` implements compact/pretty serialization and cJSON-style number formatting.
- Kept the API Rust-native while retaining cJSON's functional surface.
  - Parsing returns `Result<_, Error>` instead of `NULL`.
  - Pretty-printing, compact printing, buffered printing, preallocated printing, duplication, comparison, minification, and tree mutation/query helpers are exposed directly on `CJson` plus free-function wrappers.
- Implemented the "reference" helper family as cloning helpers.
  - In C, cJSON uses non-owning references to avoid double-free behavior.
  - In safe Rust, shared mutable tree aliases would either complicate the model substantially or push the design toward interior mutability.
  - Cloning keeps the API safe and predictable with zero `unsafe`.

## Difficulties and resolutions

- Matching cJSON's object behavior without using a linked list:
  - Solved by keeping ordered `Vec<CJsonEntry>` storage and writing lookup helpers that return the first matching key, including case-insensitive lookup.
- Matching cJSON's printing style:
  - Implemented cJSON-like pretty formatting with tabs/newlines and a custom float formatter that follows the same integer-vs-general/scientific decisions used by upstream tests.
- Keeping pointer-style replace/detach semantics ergonomic in Rust:
  - Added `detach_item_via_ptr` and `replace_item_via_ptr`, using safe raw-pointer identity comparisons without dereferencing the pointer.
- Preserving permissive cJSON parse behavior:
  - The parser accepts UTF-8 BOM, reports parse-end offsets, supports literal control characters inside strings like upstream, and handles surrogate-pair decoding.
- Sandbox/tooling issue:
  - `cargo` initially tried to use `sccache`, which is blocked in the sandbox.
  - Subsequent build/test/lint runs used `cargo ... --config build.rustc-wrapper='""'`.

## Build and test iterations

- `cargo test`: 4 meaningful runs after implementation
  - 1 compile-fix run
  - 1 integration-test correction run
  - 2 green confirmation runs
- `cargo clippy --all-targets --all-features -- -D warnings`: 2 runs
  - 1 fix-up run
  - 1 clean run

## Final summary

- Production LOC:
  - `src/lib.rs`: 1002
  - `src/parser.rs`: 326
  - `src/printer.rs`: 218
  - Total production LOC: 1546
- Test LOC:
  - `tests/upstream_compat.rs`: 214
- Total tracked LOC in the ported crate files above: 1760
- Test count:
  - 6 unit tests
  - 14 integration tests
  - Total: 20 tests
- Verification status:
  - `cargo test --config build.rustc-wrapper='""'`: pass
  - `cargo clippy --all-targets --all-features --config build.rustc-wrapper='""' -- -D warnings`: pass

## Remaining issues

- The "reference" helpers clone instead of creating aliasing, non-owning nodes.
  - This is a deliberate semantic adjustment to keep the port safe and `unsafe`-free.
- The original allocator hook API is not carried over.
  - Rust ownership and allocation make the C hook model unnecessary for the safe port.
