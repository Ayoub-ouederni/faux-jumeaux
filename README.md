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
4. If nobody does before the deadline, the author gets everything.

## How to run

You need [Node](https://nodejs.org) 20 or later. Nothing to install, no Rust, no wallet.

```sh
node demo.mjs
```

This opens <http://localhost:4105>. The page makes its own accounts and fills them with test money.

1. **The drawings.** giflib on the left, its Rust port on the right. Claim now: `Refused: identical`. Drag the shape
   over the right-hand edge, claim again: paid 50 XLM. Choose *Rewrite as corrected* and claim once more: refused.
2. **The pictures.** The whole GIF decoder. *Send out the hunter* finds a file that separates the two versions.
   *Car* is too large for one transaction, and is judged over eight.
3. **The cheats.** Twelve of them, tried on the real contract. Each is refused under its own name.
4. **Your two programs.** Drop in two of your own, compiled with [the template](template/README.md).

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

## On the test network

Contract [`CDYNTLVKBPCBTKRHQPOKEU5AZG5KQXI5MTVXOCJPJSMZCA6JBZIJ4T4R`](https://stellar.expert/explorer/testnet/contract/CDYNTLVKBPCBTKRHQPOKEU5AZG5KQXI5MTVXOCJPJSMZCA6JBZIJ4T4R),
running exactly [`js/contract.wasm`](js/contract.wasm). It has no owner and cannot be upgraded.

| What happened | The contract said |
|---|---|
| A rectangle inside the picture | [`Same`](https://stellar.expert/explorer/testnet/tx/f14b933f6356d06b38a29dca094061862b69cd72683b0af5024e5face0ee3d17) |
| A rectangle that sticks out: 50 XLM to the finder, 50 back to the client | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/8bd290621a85e2a731261950352b4a5639212fa091844875aee55b3cbebed715) |
| The same one, against the corrected port | [`Same`](https://stellar.expert/explorer/testnet/tx/219510c76967ae8d6fee1efe7f0bc984e3a70e8055e3d12ce11b15ffe295dd1a) |
| A GIF of 100 × 100 pixels, decoded twice in one transaction (290 million of the 400 million instructions allowed) | [`Same`](https://stellar.expert/explorer/testnet/tx/1608ad6dd28959f70f78599ff29cb37770820ca933d82e1209bcc9435a3d96a4) |
| A GIF of 320 × 200 pixels, judged over 8 transactions; this is the last | [`Same`](https://stellar.expert/explorer/testnet/tx/a3a852fb20f5c36f2f4c9b838f7561d50cd758a93ccfbc1ad88854990521bf58) |
| A finder who cannot receive USDC yet wins 5: the contract keeps them in their name | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/5d35c3b8ecd39b4851659cba1a054cb554ae97e51edf6b19f64fe787e15a544f), then [collected](https://stellar.expert/explorer/testnet/tx/397d13fbb030e9d1496125db38c5b3ab02820c105d1fac38e0e70e22cdb6ff46) |
| A rewrite that never answers | [`RewriteTooSlow`](https://stellar.expert/explorer/testnet/tx/849ed123cf59bd270cf68355ca19fedc7f21384a86ba78b9c7f16e61507b2aac) |
| A rewrite that replaces its own code | [`RewriteCrashed`](https://stellar.expert/explorer/testnet/tx/e7971042b279efbae1477ee6a53004f329d0f8e05a12621a0279535b3fa7a629) |
| A file of 48 bytes that announces 400 million pixels, to fake a difference | [`OriginalOutOfMemory`](https://stellar.expert/explorer/testnet/tx/62e106400950343506f2aba1273bcb9a1397b3680abf1f9fec9f5b62c3d5d5a5) |
| A claim copied from somebody else | [`NoSuchCommitment`](https://stellar.expert/explorer/testnet/tx/6519baeef2e553c286dff83fba03efbff5c780f3a1d9d133947bd70a968c9276) |
| The same difference, claimed twice | [`AlreadyPaid`](https://stellar.expert/explorer/testnet/tx/4d1580b62785eb3d0a0843740f9d70cec0cef056d29625b2b295e59e3f31c7fe) |

All of them are in [`deployments/evidence.json`](deployments/evidence.json). `node check.mjs` reads them back from the
network. Judging the rectangle cost 0.002 XLM in fees, the 100 × 100 GIF 0.01 XLM.

## Check it yourself

| Command | What it proves | Needs |
|---|---|---|
| `node check.mjs` | The 66 compiled programs match their hashes; the processor passes the official RISC-V tests; the contract online is the one in this folder and rules as this computer does; every transaction above says what we say | Node, 15 seconds |
| `npm test` | The machine, the hunter and the network code | Node |
| `cargo test` | 47 tests of the contract: every verdict, every refusal, money in equals money out, random programs against a second processor | Rust 1.101.0 |
| `node tests/native.mjs 1000` | giflib on the simulated processor answers like giflib compiled for your computer, on 1,000 damaged files | Node, downloads Zig |
| `node programs/build.mjs` | Every program is rebuilt from source, byte for byte | Rust, downloads Zig |
| `npm ci && npx playwright install && npm run test:page` | A visitor's whole path in a real browser, on the test network. `ENGINE=webkit` for Safari's | Node |
| `node tools/evidence.mjs` | Plays the transactions above again with new accounts | Node |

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
| answers | needs over 4 times as many steps (20,000 are always allowed) | `RewriteTooSlow` | **yes** |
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
- **A rewrite can dodge.** One that wastes memory on purpose gets "no verdict" instead of a loss. The ruling is on the
  ledger for the client to see, and the client can refuse such a program before signing.
- **An author can hunt their own work**, and recover the finder's share. The client still gets the rest back, and the
  input that proves the difference.
- **No difference found is not a proof** that there is none. It says that nobody took the money.
- Our hunter damages examples at random and has no other idea. A real one would use a real fuzzer.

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
