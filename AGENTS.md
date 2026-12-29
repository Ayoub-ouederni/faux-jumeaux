# For coding agents

Faux Jumeaux is a Stellar contract that runs two RISC-V programs on the same input and pays whoever makes them disagree.
The [README](README.md) says what it does and what its limits are.

## Run it

```sh
node demo.mjs            # the page, at http://localhost:4105 (PORT=4200 to change, --no-open to stay in the terminal)
```

Node 20 or later is enough. There is no `npm install` step: the Stellar SDK is bundled in `js/vendor`, and the compiled
contract and programs are in the repository.

## Test it

```sh
npm test                 # the machine, the hunter, the network code. Seconds, no network
node check.mjs           # compiled files, official RISC-V tests, the contract online, its transactions. Network
cargo test               # the contract and the machine. Rust 1.101.0. Uses js/contract.wasm: rebuild it if you changed the contract
npm ci && npx playwright install chromium webkit
npm run test:page        # the page like a visitor, on the test network, in two minutes. ENGINE=webkit for Safari's
```

## Where things are

| Path | What | If you change it |
|---|---|---|
| `crates/machine` | The processor (`execute.rs`), its memory, the rules of the verdict (`duel.rs`). `no_std`, no dependency | `node tools/build.mjs --update`, then deploy |
| `crates/contract` | The contract. `lib.rs` is the interface, `error.rs` the refusals | the same |
| `crates/browser` | The machine behind a C interface, for `js/machine.mjs` | `node tools/build.mjs --update` |
| `js/stellar.mjs` | Everything about the network: accounts, transactions, retries, the names of the refusals | |
| `js/machine.mjs`, `js/hunter.mjs` | Duels and the search for differences, on this computer | |
| `js/lineup.mjs`, `js/makers.mjs` | The ten rewrites of cJSON, the two pairs that hold, and what makes their inputs | |
| `js/cheats.mjs` | The twelve cheats, used by the page, its test and `tools/evidence.mjs` | |
| `programs` | Sources and `.fj` files. `runtime/` is the small C library given to programs | `node programs/build.mjs --update`, then deploy |
| `web` | The page. Plain modules, no build step | |
| `fj.mjs`, `cli` | The command line | |

Deploying: `node tools/deploy.mjs` (new copy, needs the Stellar CLI for its key), then `node tools/evidence.mjs`, which plays
the story again and updates the identifiers in the README. `node check.mjs` complains until all of them agree.

## Things that will surprise you

- **The loops of `execute.rs` look odd on purpose.** Stellar charges for a whole WebAssembly `block` when it is entered,
  even for branches that are not taken. An ordinary `match` cost 6,900 instructions per step; this costs under 300. For the
  same reason the contract is built with `--optimize=false`. Measure before you tidy up.
- **Memory is never a reason to pay.** A full heap or stack is "no verdict". Do not turn it into a crash: a file that
  announces a giant picture would then create a false difference.
- **Exceeding the budget cannot be caught.** It cancels the transaction. That is why every run has a limit of steps, and
  why `NeedsTrial` exists.
- **A refused claim is a successful transaction** that records its report. Errors are for calls that break the rules.
- **The number of a pact is chosen by the client.** A counter would let only one pact be opened per ledger.
- **`js/stellar.mjs` and `crates/contract/src/claims.rs` must compute the same commitment**, and the numbers in `error.rs`
  are repeated in `js/stellar.mjs`.
- `.fj` files are reproducible. If a hash changes and you did not mean it, something is wrong.
