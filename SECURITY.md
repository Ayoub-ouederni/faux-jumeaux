# How this was checked

Faux Jumeaux runs on Stellar's test network. **Nobody outside the project has audited it.** This page says what we did
ourselves, what came out, and how to do it again.

## The money: calls at random

[`storms.rs`](crates/contract/tests/storms.rs) gives four accounts, and a fifth that the token refuses to pay, long random
series of calls: sensible ones, absurd ones, claims that are true, claims that lie, proofs cut short or with one bit
changed. After every call:

- the contract holds exactly what it owes, and no money has appeared or disappeared;
- the terms of a pact have not changed;
- a true claim has never been refuted, and the first false slice of a lie has never survived its replay;
- the call has answered, or has been refused under a name of [`error.rs`](crates/contract/src/error.rs): no crash.

At the end of each series, time passes, and ordinary calls must empty the contract to the last unit. In 320 series, 42,632
calls, all of this held. `cargo test` plays 40 of them, `FJ_ROUNDS=8 cargo test --test storms` all 320.

## The processor: the official model

A verdict is worth what the processor is worth. This one is compared with three others:

- the [tests of RISC-V International](https://github.com/riscv-software-src/riscv-tests): 50 of 51 pass; the last one
  rewrites its own code, which is forbidden here (`node check.mjs`);
- a second processor, written as plainly as possible, on random programs (`cargo test`);
- [Sail](https://github.com/riscv/sail-riscv), the model RISC-V International has adopted as the official one
  (`node tests/sail.mjs`, three minutes). The 84 programs of this repository, over 1,814 runs and ten million steps, end
  with the same registers, the same output and the same number of steps; 34 more runs were left out, too long or stopped by a
  rule of ours. 4,000 random programs, followed instruction by instruction, leave the same registers and the same memory,
  and stop for the same reason.

Where we differ from the model, on purpose: code cannot be written to, and data cannot be executed; the last three
bytes of memory refuse every access, whatever its size, so that one check is enough; `fence.i` does nothing, where a
processor without that extension may refuse it.

## The contract: Scout

[Scout](https://github.com/CoinFabrik/scout-audit) 0.3.19 looks for known mistakes in Soroban contracts. It raised 81 alerts. We
read each of them, and changed nothing:

| Alert | Times | Why we left it |
|---|---|---|
| An addition, a subtraction or a multiplication could overflow | 51 | The contract is built with `overflow-checks`: an overflow cancels the transaction, it never gives a wrong number. And none is within reach: amounts and durations are bounded when the pact is proposed (`check` in `pacts.rs`), sizes when they are received |
| `extend_ttl` with twice the same number | 7 | Wanted: an entry gets the whole life it needs |
| A loop without a bound | 1 | It has one: it goes over the output, which has a largest size, by pages |
| Storage changes without an event | 18 | Scout looks at the outer functions only; the events are in those they call. What publishes nothing on purpose: `keep_alive`, one step of a trial, one piece of a list, the announcement of a contest, and `withdraw`, where the token itself publishes the transfer |
| `unsafe` | 2 | The memory of the simulated computer is a `static`, lent once per call. Clearing it by hand would cost more than most duels |
| `assert!` | 2 | One makes sure that this memory is not lent twice, the other is checked when compiling |

## Cheats

[Twelve of them](js/cheats.mjs) can be played from the page, on the real contract. Each is refused under its own name.
[`dearest.rs`](crates/contract/tests/dearest.rs) looks for the slice that costs the most to replay, because one that did not
fit in a transaction would make a lie safe.

## What this does not say

- Tests find mistakes. They do not prove that none is left.
- A long claim that nobody checks is believed. See the [limits](README.md#limits-and-what-is-not-finished).
- The compiled programs are what is judged. `node programs/build.mjs` rebuilds them from the sources next to them, byte for
  byte.

Found something? Please open an issue. There is only test money here, so nothing needs to stay secret.
