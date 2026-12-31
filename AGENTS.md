# For coding agents

Faux Jumeaux is a Stellar contract that runs two RISC-V programs on the same input and pays whoever makes them disagree.
The [README](README.md) says what it does and what its limits are.

## Run it

```sh
node demo.mjs            # the page, at http://localhost:4105 (PORT=4200 to change, --no-open to stay in the terminal)
```

Node 20 or later is enough. There is no `npm install` step: the Stellar SDK is bundled in `js/vendor`, and the compiled
contract and programs are in the repository.

## Use it while you rewrite code

`.mcp.json` declares `mcp.mjs`, whose tools compile two programs, compare them, hunt for a difference and read a pact.
The [skill](.claude/skills/faux-jumeaux/SKILL.md) says how: read it before a rewrite. Without MCP, the same commands are in
`node fj.mjs`, with `--json` for one object on the standard output. **`open`, `accept`, `claim` and the others that send something
need the yes of the person**: use the tools, which ask, or `--dry` and show them the command. Never run them on your own.

## Test it

```sh
npm test                 # the machine, the hunter, the network code. Seconds, no network
node check.mjs           # compiled files, official RISC-V tests, the contract online, its transactions. Network
cargo test               # the contract and the machine. Rust 1.101.0. Uses js/contract.wasm: rebuild it if you changed the contract
node tests/sail.mjs      # the machine against the official RISC-V model. Rust, three minutes
npm ci && npx playwright install chromium webkit
npm run test:page        # the page like a visitor, on the test network, in three minutes. ENGINE=webkit for Safari's
```

## Where things are

| Path | What | If you change it |
|---|---|---|
| `crates/machine` | The processor (`execute.rs`), its memory, the rules of the verdict (`duel.rs`), long runs cut into slices (`slice.rs`). `no_std`, no dependency | `node tools/build.mjs --update`, then deploy |
| `crates/contract` | The contract. `lib.rs` is the interface, `error.rs` the refusals, `long.rs` the long claims | the same |
| `crates/browser` | The machine behind a C interface, for `js/machine.mjs` | `node tools/build.mjs --update` |
| `js/stellar.mjs` | Everything about the network: accounts, transactions, retries, the names of the refusals | |
| `js/machine.mjs`, `js/hunter.mjs` | Duels and the search for differences, on this computer | |
| `cli/watch.mjs` | `node fj.mjs watch`: guards pacts by itself | |
| `crates/machine/tests/edges.rs` | Every limit of the machine, tried on both sides | a new limit belongs there |
| `crates/contract/tests/storms.rs` | Random calls, honest and dishonest; the money must add up after each | a new call of the contract belongs there too |
| `crates/contract/tests/records.rs` | Events, how long each entry is kept, and the exact limits | a new event, entry or limit belongs there |
| `tests/sail` | The referee that runs our programs on the official model | |
| `tools/hunters.mjs` | Measures the hunter against one that learns nothing | the numbers in the README |
| `js/liar.mjs` | A hunter who lies in a long claim, for the page, the tests and `tools/evidence.mjs` | |
| `js/lineup.mjs`, `js/makers.mjs` | The ten rewrites of cJSON, the two pairs that hold, and what makes their inputs | |
| `js/cheats.mjs` | The twelve cheats, used by the page, its test and `tools/evidence.mjs` | |
| `programs` | Sources and `.fj` files. `runtime/` is the small C library given to programs | `node programs/build.mjs --update`, then deploy |
| `tools/portraits.mjs` | Takes the pictures of `docs/` on the real page | |
| `web` | The page. Plain modules, no build step | |
| `fj.mjs`, `cli` | The command line | |
| `mcp.mjs` | The connector: speaks MCP, and runs `fj.mjs --json` for each tool. No logic of its own, except asking the person | `tests/mcp.test.mjs` speaks to it in both dialects |
| `programs/rust.mjs` | Compiles a Rust package or a single file for the machine | `node programs/build.mjs`: the bytes must not change |
| `action.yml`, `template/hunt.yml` | The hunt as a GitHub action, and how to use it elsewhere | `.github/workflows/hunt.yml` runs it on giflib-rs |

Deploying: `node tools/deploy.mjs` (new copy, needs the Stellar CLI for its key), then `node tools/evidence.mjs`, which
plays the story again and updates the identifiers in the README (`node tools/evidence.mjs film liar` for these scenes
only). `node check.mjs` complains until all of them agree.

## Things that will surprise you

- **The loops of `execute.rs` look odd on purpose.** Stellar charges for a whole WebAssembly `block` when it is entered,
  even for branches that are not taken. An ordinary `match` cost 6,900 instructions per step; this costs under 300. For the
  same reason the contract is built with `--optimize=false`. Measure before you tidy up.
- **Memory is not a reason to pay, unless the pact says so** (`memory_factor`). A full heap or stack is "no verdict". Do not
  turn it into a crash: a file that announces a giant picture would then create a false difference.
- **A slice that costs more than a transaction would make a lie safe.** After any change to the machine, run
  `cargo test --test dearest -- --include-ignored --nocapture`: it looks for the most expensive slices there are. The dearest
  of all is kept in `tests/dearest.fj`, for `tools/evidence.mjs` to replay on the network; `FJ_UPDATE=1` writes a new one.
- **Where a long run is cut is part of the rules.** `slice.rs` cuts at the same steps for everybody. Change one constant and
  no claim made before can be checked any more. A test in `crates/machine/tests/slices.rs` holds the fingerprints still.
- **Exceeding the budget cannot be caught.** It cancels the transaction. That is why every run has a limit of steps, and
  why `NeedsTrial` exists.
- **A refused claim is a successful transaction** that records its report. Errors are for calls that break the rules.
- **The number of a pact is chosen by the client.** A counter would let only one pact be opened per ledger.
- **`js/stellar.mjs` must compute the same commitments as `claims.rs` and `long.rs`** in `crates/contract/src`, and repeats
  the numbers of `error.rs`.
- **Standard output belongs to somebody.** `mcp.mjs` and `--json` put nothing on it but their answer: news go to the other one.
- **What is shown is what is sent.** `--dry` gives a fingerprint of the plan, and `--plan` refuses to send if a file has
  changed since. A new command that moves money must go through `announce` in `cli/pacts.mjs`.
- `.fj` files are reproducible. If a hash changes and you did not mean it, something is wrong.
