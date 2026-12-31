---
name: faux-jumeaux
description: Look for inputs on which an original program and its rewrite do not answer the same, and fix the rewrite until none comes out. Use when rewriting or porting code (C to Rust, or C to C), when asked whether a rewrite or a port behaves like the original, or to open, accept or claim a pact about it.
---

# Hunt, fix, start again

The tools come from the `faux-jumeaux` MCP server. Both programs run on the simulated processor of a contract, so what you find
here is what the contract would pay for.

## The loop

1. **Write the adapter once.** A C file whose `main` reads the input with `fj_read`, calls the function, and writes everything
   it answers with `fj_write` or `fj_write_int`: return value, buffers it fills, errors. What the adapter does not write
   cannot be compared. Start from `template/adapter.c`; the functions are in `programs/runtime/fj.h`.
   The same adapter goes with both versions.
2. **Compile both** with `compile`: adapter and original, then adapter and rewrite. A Rust rewrite is a `.rs` file or a
   `Cargo.toml`, and exports `#[no_mangle] pub extern "C" fn` with the signature of the C function.
3. **`hunt`**, with several examples as different as possible: ordinary ones, the edges, the errors. Give it the finds of
   before too.
4. **A difference comes back** with the exact input and both answers. Run through the original by hand on that input, find
   the cause, and fix the rewrite: the cause, not that one input. Keep the input (`save_to`) in a folder of the project.
5. **Compile and hunt again**, with the kept inputs among the examples, until nothing is found.
6. **Then look longer**: at least two more hunts of 60 seconds or more, with other examples.

## What to say

- Never "identical", "equivalent" or "proven". Say: "nothing found in 1,284,300 inputs, of which 1,102,000 were answered by
  both programs", with the numbers of the tool.
- If few inputs were compared (`inputs_compared`), say so: the adapter or the examples are to be improved. That hunt says little.
- List every difference you found and what you changed for it.
- A 32-bit processor ran them: `long` and `size_t` have 4 bytes. Differences that only show on 64 bits are not looked for.

## What not to do

- Do not touch the original, even if it is wrong. It is right by definition here: report its bug to the person.
- Do not use `fj_out_of_scope()`, or drop something from the adapter's output, to make a difference go away. If it looks
  deliberate, show the input to the person and let them decide.

## Money

`open_pact`, `accept_pact` and `claim_pact` are for two people who do not trust each other, on the Stellar test network.
Use them only when asked. Each shows a dialog to the person, and sends nothing without their yes.

- If the person says no, stop there.
- If the application has no dialog, you get a command: show it to the person, with what it would send. Never run it, nor
  `node fj.mjs open`, `accept`, `claim` or any other command that sends something, in a terminal yourself.
- Before `open_pact`, hunt: money on two programs that differ is lost.
