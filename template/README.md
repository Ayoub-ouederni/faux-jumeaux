# Your two programs

You have a function that has worked for years, and a rewrite of it. This folder takes you from the two
sources to a pact that pays whoever tells them apart. You need Node 20 or later, and nothing else: the
C compiler is downloaded by the first command (50 MB, checked against its hash).

| File | What it is |
|---|---|
| `original.c` | Reads durations such as `1h30m15s`. The reference. |
| `rewrite.c` | The same thing, shorter. It has one difference with the original. |
| `adapter.c` | Turns bytes into a call of the function, and its answer into bytes. Compiled with both. |

## 1. Compile

Run these from the root of the repository.

```sh
node fj.mjs build template/adapter.c template/original.c -o original.fj
node fj.mjs build template/adapter.c template/rewrite.c -o rewrite.fj
```

## 2. Look for a difference

```sh
node fj.mjs compare original.fj rewrite.fj "1h30m15s"
node fj.mjs hunt original.fj rewrite.fj "1h30m15s"
```

The first command says `Same`. The second damages the example until the two programs disagree, which
takes less than a second here, and prints the shortest input it can find.

## 3. Put money on it

```sh
node fj.mjs open original.fj rewrite.fj --amount 100
```

This makes test accounts for a client and an author, publishes both programs, locks 100 test XLM and
prints the number of the pact. Then claim it with what the hunter found:

```sh
node fj.mjs claim PACT "90"
```

The contract runs both programs on `90`, sees 90 seconds on one side and 0 on the other, and pays 50 XLM
to the account called `hunter`. Try `"2h"` first if you want to see a refusal.

You can also drop the two `.fj` files on the page: `node demo.mjs`, last tab.

## Now with your own code

Replace `original.c` and `rewrite.c`, then write the adapter. A rewrite in Rust is a `.rs` file or a `Cargo.toml`, whose
function is `#[no_mangle] pub extern "C" fn`; it needs `rustup toolchain install 1.101.0 --component rust-src`. It is a `main` that uses the few functions
of [`fj.h`](../programs/runtime/fj.h):

```c
#include "fj.h"

int main(void) {
  char text[33] = {0};
  if (fj_read(text, 32) == 0) fj_out_of_scope(); /* an input we agreed not to compare */
  fj_write_int(parse_duration(text));            /* everything written here is compared */
  return 0;                                      /* and so is the exit code */
}
```

- **Write everything a caller can see**: return values, output buffers, error codes. What is not written
  is not compared.
- **Say what does not count** with `fj_out_of_scope`. Only the original has this right. Both sides read the
  adapter before they sign, so an exception cannot be added later.
- **A full memory is not a difference**, unless the pact has the memory clause. The machine has 16 MB. When they are
  used up, `malloc` stops the program with "no verdict" instead of returning a null pointer.
- **Several files and folders**: `node fj.mjs build adapter.c lib/a.c lib/b.c -I lib/include -D NDEBUG -o a.fj`.
- **Another language** works if it can produce a static library for `riscv32im` with a C interface. The Rust
  port of giflib is built this way: see [`programs/build.mjs`](../programs/build.mjs).

## What fits

Programs without files, clock, network or threads: parsers, decoders, encoders, checksums, formatters.
One transaction holds about 1.1 million steps for both programs together, and larger inputs are judged
over several. A compiled program is at most 65,000 bytes, an input 60,000. `long` has 4 bytes and `char` is
unsigned, as usual on RISC-V. There is no floating point unit; the compiler emulates one, slowly.
The C library is small: `string.h`, `stdlib.h`, `ctype.h` and what giflib needs.
