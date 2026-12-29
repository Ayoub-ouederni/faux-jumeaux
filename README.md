# Faux Jumeaux

**A Stellar contract that runs two versions of a program on the same input, and pays whoever makes them disagree.**

An AI rewrote your C library in Rust and every test passes. Does it really behave the same? This contract contains a
small RISC-V processor. It runs the original and the rewrite itself, inside one transaction. If the answers differ,
the finder is paid on the spot, out of the part of the price that was held back.

![A shape sticks out of the picture. The Rust version draws the rest on the wrong side, and the contract has just paid 50 XLM.](docs/page.jpg)

*Faux jumeaux* is French for fraternal twins: born together, easy to mistake for one another, not the same.

## Who it is for

**Whoever receives a rewrite and has to decide whether to pay for it**: a company moving C to Rust, a maintainer
offered an AI-made port, an agency that must deliver one. Today the author of the port runs the author's own tests.
[Researchers re-tested eleven published AI translators from C to Rust](https://arxiv.org/abs/2611.23839) by comparing the
two programs on generated inputs: all eleven had released faulty translations, and the tools' own checks had accepted 86.

Holding back part of the price until the work has proven itself is an old habit of the building trade. Here that money
becomes the prize, and nobody has to be trusted to decide who gets it:

1. The **client** locks the money in a pact that names two programs, by their SHA-256.
2. The **author** of the rewrite looks at both and accepts.
3. **Anyone** may show an input that separates them. The contract runs both, and pays the finder a share agreed in
   advance; the rest goes back to the client.
4. If nobody does in the time agreed, the author gets everything. The clock starts when the author accepts, so a slow
   author cannot shorten the hunt.

## How to run

You need [Node](https://nodejs.org) 20 or later. Nothing to install, no Rust, no wallet.

```sh
node demo.mjs
```

This opens <http://localhost:4105>. The page makes its own accounts and fills them with test money.

1. **The drawings.** giflib on the left, its Rust port on the right. Claim now: `Refused: identical`. Drag the shape
   over the right-hand edge, claim again: paid 50 XLM. Choose *Rewrite as corrected* and claim once more: refused.
2. **The line-up.** cJSON, and ten rewrites of it in Rust, nine of them by AI. Type any text: whoever answers something else
   than the original steps forward. *Send out the hunter* unmasks all ten in seconds. Below them, two rewrites that hold.
3. **The pictures.** The whole GIF decoder. *Send out the hunter* finds a file that separates the two versions.
   *Car* is too large for one transaction, and is judged over eight or so.
4. **The cheats.** Twelve of them, tried on the real contract. Each is refused under its own name.
5. **Your two programs.** Drop in two of your own, compiled with [the template](template/README.md).

If the test network is down, everything except the money still works, and the page says so.

## A true story

[giflib](https://giflib.sourceforge.net) has read GIF files since 1989. [giflib-rs](https://github.com/google/giflib-rs)
is an AI-assisted port of it to Rust, in Google's GitHub organisation (and "not an officially supported Google product").
It is careful work. Still, when a shape sticks out of the picture, version 6.1.3 draws the rest at the start of the next row:

```
original in C    6.1.3 in Rust    corrected
......##         ......##         ......##
......##         ##....##         ......##
........         ##......         ........
```

A contributor reported nine differences of this kind in
[pull request 43](https://github.com/google/giflib-rs/pull/43), and Google accepted the correction on 26 November 2026.
On 29 December, the version on crates.io was still the one of August. We did not find these; we use them because they
are real, documented and harmless. The project also lists differences it chose on purpose. We do not call those bugs, and
the pact on GIF files leaves out the ones it could meet.

## Ten rewrites of one library

For a [thesis](https://github.com/margra2/cjson-rust-porting), Marco Grassi had [cJSON](https://github.com/DaveGamble/cJSON)
rewritten in Rust ten times: once by hand, once each by Claude Opus 4.6, GPT-5.4, Gemini 3 Pro Preview and Qwen3.5-27B, five
times by Kimi K2.7-Code. All ten had lost the 14 security holes known in the original, which is what the thesis was after.

We asked another question: do they still read JSON the same way? The pact counts only what a text means: `1e21` and `1e+21`
are one answer, and invalid UTF-8 and `\u0000` are left out. Even so, each of the ten parts from cJSON on some text: 4 to 81 texts
made at random were enough to find the first one.

| Text | cJSON | One of the rewrites |
|---|---|---|
| `"中"` | `"中"` | `"ä¸­"` |
| `01` | `1` | `0` |
| `1e400` | `null` | `inf`, which is not JSON |
| `nulé` | refuses | crashes |
| `1e` | `1` | refuses. Here the original is the careless one |

These are differences, not bugs: the rewrites aimed at good Rust rather than at a perfect copy, and the thesis had already
reported several of them. One or five tries per model also say nothing about which AI is best, so we do not rank them.

Two other rewrites made with AI hold. [jsmn-rs](https://github.com/Benjmhart/jsmn-rs) and
[picohttpparser-rs](https://github.com/Benjmhart/picohttpparser-rs) gave the same answers as their originals to more than four
million random inputs each. On the test network, nobody disputed the pacts about them, and the author's side was paid in full
(with accounts of ours: nobody named here has anything to do with this demo).

## On the test network

Contract [`CDKLLNPYGRTRF2VSGLNCFPFCQAVQ5FIFT57JRCM2ELR6PKATSGE5ICTK`](https://stellar.expert/explorer/testnet/contract/CDKLLNPYGRTRF2VSGLNCFPFCQAVQ5FIFT57JRCM2ELR6PKATSGE5ICTK),
running exactly [`js/contract.wasm`](js/contract.wasm). It has no owner and cannot be upgraded.

| What happened | The contract said |
|---|---|
| A rectangle inside the picture | [`Same`](https://stellar.expert/explorer/testnet/tx/c85ef8e930ced23397ffa9478a84f6961f29cd65167d5d1f353d8bbedbc75180) |
| A rectangle that sticks out: 50 XLM to the finder, 50 back to the client | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/ed8a191ae9dd84dbad220e9d64020a5c843f9dc32c522b2418e0e06c8d8ccc0d) |
| The same one, against the corrected port | [`Same`](https://stellar.expert/explorer/testnet/tx/7ea62f204eb72edc0b1be99f4f6f9d6958050b0d8a51e0d53e39a896a226475d) |
| A GIF of 100 × 100 pixels, decoded twice in one transaction (290 million of the 400 million instructions allowed) | [`Same`](https://stellar.expert/explorer/testnet/tx/81019cfb329bc32166f0c96397cbf000f503a965248b1f7200386255dfc69ed0) |
| A GIF of 320 × 200 pixels, judged over several transactions; this is the last | [`Same`](https://stellar.expert/explorer/testnet/tx/2dd409d5428a932b7b043e4e21aaceb7799958cc3353e8ce1504398e6db358ae) |
| A finder who cannot receive USDC yet wins 5: the contract keeps them in their name | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/e757f210b6a1357dcbaef2c613c76fe3a83542d9634099d021b2a8f7eadbdc59), then [collected](https://stellar.expert/explorer/testnet/tx/a23c13d799cc8a224a8921a8664a3fe151b8cac47002869bd3f4f2021a4fa022) |
| cJSON and a rewrite by Gemini 3 Pro Preview, on `1e400`: 5 XLM to the finder. The nine others were paid for too | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/89e8f43ccf6ae47ab4515c7fdbed9f3b4a90d36c521d572b6aff2a0f8f65f9d2) |
| Nobody separated jsmn from jsmn-rs in time: the author gets the 100 XLM | [`release`](https://stellar.expert/explorer/testnet/tx/230f13eb12aea413d28f454ce775fce99c16df7d623035b639c75b2b966f0446) |
| A rewrite that never answers | [`RewriteTooSlow`](https://stellar.expert/explorer/testnet/tx/1f4b918f4253c0937df4bc38855a7ca20fa7fcf49d217b15a934fbeb3e462ae0) |
| A rewrite that replaces its own code | [`RewriteCrashed`](https://stellar.expert/explorer/testnet/tx/d72e0ef45e35b167d330991d919f6bfbc71dc112e94e80363a69979640b35029) |
| A file of 48 bytes that announces 400 million pixels, to fake a difference | [`OriginalOutOfMemory`](https://stellar.expert/explorer/testnet/tx/3d115d8a52437a17838ceb9cd5c111f934880d201eb477caa2ae453326995f93) |
| A claim copied from somebody else | [`NoSuchCommitment`](https://stellar.expert/explorer/testnet/tx/f8c56dbb5d94992329a938bfb53601e127f5ab14c6444f62b36fc4ce1e7cb03c) |
| The same difference, claimed twice | [`AlreadyPaid`](https://stellar.expert/explorer/testnet/tx/0340e546fda2978c78f90004727d6483b85866bd8192e918e20c69e16f91fea1) |

A verdict, even "no", is recorded by a transaction that succeeds. A call that breaks a rule fails, and the details of the
transaction give the number of the error: 32 is `NoSuchCommitment`, 23 is `AlreadyPaid`, and
[`error.rs`](crates/contract/src/error.rs) has them all.

All of them are in [`deployments/evidence.json`](deployments/evidence.json). `node check.mjs` reads them back from the
network. Judging the rectangle cost 0.002 XLM in fees, the 100 × 100 GIF 0.01 XLM.

## Check it yourself

| Command | What it proves | Needs |
|---|---|---|
| `node check.mjs` | The 81 compiled programs match their hashes; the processor passes 50 of the 51 official RISC-V tests (the last one rewrites its own code, which is forbidden here); the contract online is the one in this folder and rules as this computer does; the transactions above succeeded or failed as we say, and their inputs, judged again, give the same verdicts | Node, 15 seconds |
| `npm test` | The machine, the hunter and the network code | Node |
| `cargo test` | 49 tests of the contract and the processor: every verdict, every refusal, money in equals money out, random programs against a second processor | Rust 1.101.0 |
| `node tools/build.mjs` | The contract and the page's processor are rebuilt from source, byte for byte | Rust, Stellar CLI 30.1.0 |
| `node tests/native.mjs 1000` | giflib, cJSON, jsmn and picohttpparser on the simulated processor answer like the same sources compiled for your computer, on 1,000 inputs each | Node, downloads Zig |
| `node programs/build.mjs` | Every program is rebuilt from source, byte for byte | Rust, downloads Zig |
| `npm ci && npx playwright install && npm run test:page` | A visitor's whole path in a real browser, on the test network. `ENGINE=webkit` for Safari's | Node |
| `node tools/evidence.mjs` | Plays the transactions above again with new accounts, in twelve minutes: two pacts have to reach their deadline | Node |

## How it works

**The processor.** [`crates/machine`](crates/machine) runs RV32IM, the basic 32-bit RISC-V, with 2 MB of memory. The same
code is compiled into the contract, into the page and into the command line, so a difference found at home is a difference
on the ledger. One step costs about 270 to 300 of Stellar's instructions, and one transaction holds 1.1 million steps.
A larger input is judged over several transactions: the memory is put away between two of them, 1 KB page by 1 KB page,
and where the run is cut never changes the verdict.

**The verdict.** The original is right by definition.

| Original | Rewrite | Verdict | Paid? |
|---|---|---|---|
| answers | same bytes, same exit code | `Same` | no |
| answers | other bytes | `DifferentOutput` | **yes** |
| answers | crashes, or says "this input does not count" | `RewriteCrashed` | **yes** |
| answers | needs over 4 times as many steps (200,000 are always allowed) | `RewriteTooSlow` | **yes** |
| answers | runs out of memory | `RewriteOutOfMemory` | no |
| crashes, runs out of memory or steps, or says "this input does not count" | is not run | `OriginalCrashed`, `OriginalOutOfMemory`, `OriginalTooLong`, `OutOfScope` | no |

Memory is never a reason to pay: the 2 MB are a limit of our machine, not of the programs.

**The claim.** A finder first records a commitment, and shows the input at least one ledger later. Copying either is
useless, because the finder's address is inside:

```
sha256("faux-jumeaux/claim/1" | contract | pact | finder | salt | sha256(input))
```

Addresses are in XDR (`ScAddress`), the number of the pact is 8 bytes, big-endian, the salt 32 bytes. When a claim takes
several transactions its input becomes public before the end, so claims are ranked by the order in which they were opened:
a later one that finishes first waits for the earlier ones.

**The money.** The contract has no administrator and no way to change a verdict, and works with any Stellar asset. If a
payment cannot be delivered, for instance because the finder has no trustline, the money stays in their name until they
`withdraw` it.

## Your two programs

[`template/`](template/README.md) goes from two C files to a paid pact in five commands. The part you write is a short
`main` that turns bytes into a call of your function:

```c
int main(void) {
  char text[33] = {0};
  if (fj_read(text, 32) == 0) fj_out_of_scope(); /* an input we agreed not to compare */
  fj_write_int(parse_duration(text));            /* everything written here is compared */
  return 0;
}
```

`node fj.mjs` lists all the commands: compile, compare, hunt, open a pact, claim.

## Limits, and what is not finished

- **Test network only.** The money is test money, and the contract has not been audited.
- **In the demo you play the finder.** The page plays the client and the author, with accounts it throws away.
- **Small, pure programs.** Parsers, decoders, checksums, formatters: up to 65,000 bytes compiled, 60,000 bytes of input,
  no files, clock, network or threads. Floating point is emulated, and slow.
- **A difference is not always a bug**, and the contract does not pretend to know. The parties agree on what counts by
  writing the adapter, before the author accepts.
- **It is a RISC-V build that is judged.** `long` has 4 bytes and `char` is unsigned. A bug that only exists on another
  processor will not show.
- **Long runs must be frugal.** An input judged over several transactions can touch about 380 KB of memory in all, because
  a transaction reads at most 400 entries. Under 1.1 million steps, all 2 MB can be used.
- **A rewrite can dodge.** One that wastes memory on purpose gets "no verdict", or cannot be judged at all, instead of
  losing. The parties see the programs before they sign, and this is the thing to look for.
- **An author can hunt their own work**, and recover the finder's share. The client still gets the rest back, and the
  input that proves the difference.
- **No difference found is not a proof** that there is none. It says that nobody took the money.
- Our hunter damages examples, or makes inputs, at random and has no other idea. A real one would use a real fuzzer.

## Has this been done before?

The principle has. **[Hydra](https://github.com/IC3Hydra/Hydra)**
([USENIX Security 2018](https://www.usenix.org/conference/usenixsecurity18/presentation/breindenbach)) runs several
versions of an Ethereum contract side by side and pays a bounty when they disagree.
**[Bug Buster](https://github.com/crypto-bug-hunters/bug-buster)** offers bounties on RISC-V programs, on Cartesi's
rollups. In this hackathon, [peira](https://github.com/pextacy/peira),
[break-glass](https://github.com/AaroneGeorge/break-glass) and [decoy](https://github.com/capinhoooo/decoy) execute
attacks on Soroban contracts and pay for them, and [Perihelion](https://github.com/nerain-prakas/Perihelion) replays
counter-examples to financial strategies.

We found nobody who does this for an ordinary library and its rewrite, with the original as the only rule, the
held-back price as the bounty, and the whole execution inside a Stellar transaction.

**Why not compile both versions as contracts, and compare?** A transaction that exceeds its budget is cancelled as a
whole, and no contract can catch that. A rewrite that loops for ever would never get a verdict, nor could a long run be
cut into several transactions. Here the referee counts the steps, names every crash, and can stop in the middle. The
library also runs as it is, `malloc` included.

**Why not a zero-knowledge proof?** That would allow larger programs. It would also ask every finder for a proving machine
and the contract for a verifier. Here a finder needs a browser.

## In this repository

| Folder | Contents |
|---|---|
| [`crates/machine`](crates/machine) | The processor and the rules of the verdict |
| [`crates/contract`](crates/contract) | The Soroban contract |
| [`crates/browser`](crates/browser) | The same processor for the page and the command line |
| [`programs`](programs) | Adapters, cheating programs, third-party sources, and the compiled `.fj` files |
| [`template`](template) | Your two programs |
| [`web`](web), [`js`](js), [`cli`](cli) | The page, the shared code, the command line |
| [`deployments`](deployments) | Where the contract is, and the transactions |

If the test network is reset, `node tools/deploy.mjs` puts everything back, and the page does it by itself.
Working with a coding agent? See [AGENTS.md](AGENTS.md).

## Licence

Apache-2.0. The third-party code keeps its own licences: see [NOTICE](NOTICE).
