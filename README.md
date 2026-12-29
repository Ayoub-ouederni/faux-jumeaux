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
4. **The film.** A billion steps, far more than any transaction can run. The Rust version hides the eyes of the wrong
   gentleman too. Then *let somebody lie* about the corrected version, find the false fingerprint, and have the contract
   replay that slice alone: the liar pays you.
5. **The cheats.** Twelve of them, tried on the real contract. Each is refused under its own name.
6. **Your two programs.** Drop in two of your own, compiled with [the template](template/README.md).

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

![Ten gentlemen with bowler hats and numbers, one for each rewrite of cJSON. Those who answer something else than the original have stepped forward; under each one, the text that gave it away.](docs/lineup.jpg)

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

Contract [`CDJUMCQACPYAZVY2FCMLFTOSVCQ4ZBO67IZGEZNWIC23MS7DBALBSGU3`](https://stellar.expert/explorer/testnet/contract/CDJUMCQACPYAZVY2FCMLFTOSVCQ4ZBO67IZGEZNWIC23MS7DBALBSGU3),
running exactly [`js/contract.wasm`](js/contract.wasm). It has no owner and cannot be upgraded.

| What happened | The contract said |
|---|---|
| A rectangle inside the picture | [`Same`](https://stellar.expert/explorer/testnet/tx/fa754990a41a26c2f5e9e87e35d68921beb6562429d82ba7a62be3af402e77b2) |
| A rectangle that sticks out: 50 XLM to the finder, 50 back to the client | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/72a4778951ce6fb1988b7fcc40aa8077594a3e68ab440a06cf157dc636fe47a2) |
| The same one, against the corrected port | [`Same`](https://stellar.expert/explorer/testnet/tx/06af72b0c4c0f2d4ed9d8e974380693c46364ffae7feccc697e952562f3533c6) |
| A GIF of 100 × 100 pixels, decoded twice in one transaction (265 million of the 400 million instructions allowed) | [`Same`](https://stellar.expert/explorer/testnet/tx/0dd8263ebdbdc828e8604e90d2354dbb4c5818766a2768b37fde98b3a3b49e90) |
| A GIF of 320 × 200 pixels, judged over several transactions; this is the last | [`Same`](https://stellar.expert/explorer/testnet/tx/bfe3d7657c9d333824ebcfeaaa0fc0070ddc2d1af2846333ebc7ec40ee628ee9) |
| A finder who cannot receive USDC yet wins 5: the contract keeps them in their name | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/2ad6ea9b3bbc42b4eea61e195f3f478a92ab7cc58904ed6f1b9fa1dce99285dd), then [collected](https://stellar.expert/explorer/testnet/tx/338c10c29159fd309c7e1a0e7dfa302905b07d4585dabad7b187103e28c19bd9) |
| cJSON and a rewrite by Gemini 3 Pro Preview, on `1e400`: 5 XLM to the finder. The nine others were paid for too | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/d0a6c917ad1c4229a68a9a4b308a4e5bd153c8a75c4b7fa77bacf26af8d13a4c) |
| Nobody separated jsmn from jsmn-rs in time: the author gets the 100 XLM | [`release`](https://stellar.expert/explorer/testnet/tx/c2e871838c2e8d098b40b49bcf605f0cfee82d1ee1cb414ed01d462dd86e6335) |
| A film: 1.16 billion steps, 2,296 fingerprints, 20 XLM put down. Nobody could prove the claim false, and the finder got 50 XLM | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/df08351d2fda6523a37ea78412f9f166503c13946604480fd19b7b8558d88528), then [paid](https://stellar.expert/explorer/testnet/tx/fdb7a5149cfb161b2b188a79bb86a6bbe4313cc74d41fccc4ecbb00debca2d7e) |
| Somebody doubts a slice of it; the contract replays that slice | [it was true](https://stellar.expert/explorer/testnet/tx/68f0b7b04b1e0e59580d2787f3ec7fc1fa9659ea056b9eae50ad9c7b0ed61ad2) |
| A liar claims that the corrected port differs too | [it was false](https://stellar.expert/explorer/testnet/tx/223d4058e1aa79b503240945d30971be856e0d24506841328d36b2d50d2c8bc0): the 20 XLM are lost |
| A port that needs 3.5 times the memory of the original, in a pact that allows twice | [paid](https://stellar.expert/explorer/testnet/tx/a33955303246886f18e23cb2851436ee589c7c89fe2ca66ec67c4d3ceb9fc60b) |
| A rewrite that never answers | [`RewriteTooSlow`](https://stellar.expert/explorer/testnet/tx/8d6b85732b1eddea74e5f6a34283454a62b22d48fb9aa692d2b3cc23063c198e) |
| A rewrite that replaces its own code | [`RewriteCrashed`](https://stellar.expert/explorer/testnet/tx/186b75269dea389cf021428c938a52aef7526b40a4b4ffed67aa0718bbf393cd) |
| A file of 48 bytes that announces 400 million pixels, to fake a difference | [`OriginalOutOfMemory`](https://stellar.expert/explorer/testnet/tx/acc2e3cd92686f24566a444b2cfdda6fecbc3ba0e6b3cab1d518926b24d85443) |
| A claim copied from somebody else | [`NoSuchCommitment`](https://stellar.expert/explorer/testnet/tx/860e87f4526fb1f3a6f77eed66b86d066426c535c0952089a3f116dc0d48bb47) |
| The same difference, claimed twice | [`AlreadyPaid`](https://stellar.expert/explorer/testnet/tx/fa5cceb617885afca11be2d39edf4ecc8add5fc4d82dcc2ad62f639a99d9eb18) |

A verdict, even "no", is recorded by a transaction that succeeds. A call that breaks a rule fails, and the details of the
transaction give the number of the error: 32 is `NoSuchCommitment`, 23 is `AlreadyPaid`, and
[`error.rs`](crates/contract/src/error.rs) has them all.

All of them are in [`deployments/evidence.json`](deployments/evidence.json). `node check.mjs` reads them back from the
network. Judging the rectangle cost 0.002 XLM in fees, the 100 × 100 GIF 0.01 XLM, and the whole claim about the film 0.3 XLM.

## Check it yourself

| Command | What it proves | Needs |
|---|---|---|
| `node check.mjs` | The 84 compiled programs match their hashes; the processor passes 50 of the 51 official RISC-V tests (the last one rewrites its own code, which is forbidden here); the film takes its billion steps; the contract online is the one in this folder and rules as this computer does; the transactions above succeeded or failed as we say, and their inputs, judged again, give the same verdicts and the same fingerprints | Node, 20 seconds |
| `npm test` | The machine, the hunter and the network code | Node |
| `cargo test` | 81 tests of the contract and the processor: every verdict, every refusal, money in equals money out after thousands of random calls, random programs against a second processor | Rust 1.101.0 |
| `node tests/sail.mjs` | The processor does what [the official model of RISC-V](https://github.com/riscv/sail-riscv) does, on our programs and on thousands of random ones | Rust, three minutes, downloads Zig and the model |
| `node tools/hunters.mjs` | What our hunter finds, and how fast | Node, two minutes |
| `node tools/build.mjs` | The contract and the page's processor are rebuilt from source, byte for byte | Rust, Stellar CLI 30.1.0 |
| `node tests/native.mjs 1000` | giflib, cJSON, jsmn and picohttpparser on the simulated processor answer like the same sources compiled for your computer, on 1,000 inputs each | Node, downloads Zig |
| `node programs/build.mjs` | Every program is rebuilt from source, byte for byte | Rust, downloads Zig |
| `npm ci && npx playwright install && npm run test:page` | A visitor's whole path in a real browser, on the test network. `ENGINE=webkit` for Safari's | Node |
| `node tools/evidence.mjs` | Plays the transactions above again with new accounts, in fourteen minutes: some pacts have to reach their deadline | Node |

## How it works

**The processor.** [`crates/machine`](crates/machine) runs RV32IM, the basic 32-bit RISC-V, with 16 MB of memory. The same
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
| answers | needs more memory than the pact allows | `RewriteTooHungry` | **yes**, if the pact has this clause |
| answers | runs out of memory | `RewriteOutOfMemory` | no, without that clause |
| crashes, runs out of memory or steps, or says "this input does not count" | is not run | `OriginalCrashed`, `OriginalOutOfMemory`, `OriginalTooLong`, `OutOfScope` | no |

Memory is not a reason to pay unless the parties say so: the 16 MB are a limit of our machine, not of the programs. A pact
may add a clause, "at most N times the memory of the original" (512 KB are always allowed). It has a use: giflib-rs 6.1.3
decodes to four bytes a pixel where giflib takes one, and its corrected version no longer does.

**Long claims.** One transaction holds a million steps, and a trial over several asks for a signature per million. For
more, up to a billion steps of the original, a pact may take long claims. The finder runs both programs at home, puts down
a bond, and lists a fingerprint of the whole machine (registers, memory, output) after every slice of 600,000 steps. From
then on anybody may contest one slice, and the contract replays it, alone, in one transaction. If the fingerprint was
false, the claim is dead, and the bond goes half to whoever contested, half to the author. If nobody proves anything in
the time the pact gives, the finder is paid.

There is no long exchange between accuser and accused: one honest checker, one slice, one answer. For this to be safe,
every slice must fit in a transaction, whatever the program does. We made them as expensive as we could, and the dearest
took 359 of the 400 million instructions allowed, on the test network ([`dearest.rs`](crates/contract/tests/dearest.rs)).

![The last picture of a film, decoded twice. In C, a bar hides the eyes of the second gentleman, as ordered. In Rust, it hides those of the first one too. 28 of the 80 pictures differ, after more than a billion steps.](docs/film.jpg)

**The hunter.** It damages examples at random, keeps every input that makes either program run code it had not run before,
and damages those in turn. Big fuzzers work that way too. `node tools/hunters.mjs` measures what this brings on the ten
rewrites of cJSON, from one ordinary JSON text, over twelve draws of 60,000 inputs at most: without learning, three
rewrites are never told apart, and a fourth only half of the time; with it, all ten are, every time.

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

`node fj.mjs` lists all the commands: compile, compare, hunt, open a pact, claim. One of them works by itself:

```sh
node fj.mjs watch
```

It listens to the contract and hunts in every open pact, starting from the words it finds inside the two programs. It claims
the differences it meets, checks the long claims of others and contests the false ones. Left alone for a minute and a half with two pacts on the
test network, it [won the first](https://stellar.expert/explorer/testnet/tx/c620254cbe811dae77807ae4e34659f7b88f648fac9bd2595b6b2c7ea6214e63)
and [caught a liar](https://stellar.expert/explorer/testnet/tx/bfa4e452b7e5aa5f9896bc5ad2f732d28367b6ebc1c77060cf146bb233bfc11e) in the second.

## Limits, and what is not finished

- **Test network only.** The money is test money, and nobody outside the project has audited the contract. What we checked
  ourselves, and how, is in [SECURITY.md](SECURITY.md).
- **In the demo you play the finder.** The page plays the client and the author, with accounts it throws away.
- **Small, pure programs.** Parsers, decoders, checksums, formatters: up to 65,000 bytes compiled, 60,000 bytes of input,
  no files, clock, network or threads. Floating point is emulated, and slow.
- **A difference is not always a bug**, and the contract does not pretend to know. The parties agree on what counts by
  writing the adapter, before the author accepts.
- **It is a RISC-V build that is judged.** `long` has 4 bytes and `char` is unsigned. A bug that only exists on another
  processor will not show.
- **A long claim needs somebody to check it.** One honest checker is enough, and none is not: a lie that nobody contests is
  paid. A real pact should leave days, not the two to twenty minutes of the demo, and `node fj.mjs contest` does the work.
  Nor do we promise anything against a network that keeps contests out: one of them can fill more than half a ledger.
- **A trial over several transactions must be frugal.** It can touch about 380 KB of memory in all, because a transaction
  reads at most 400 entries. Within one transaction, or in a long claim, all 16 MB can be used.
- **A rewrite can dodge.** One that wastes memory on purpose gets "no verdict" instead of losing. The memory clause is the
  answer, for parties who want it.
- **An author can hunt their own work**, and recover the finder's share. The client still gets the rest back, and the
  input that proves the difference.
- **No difference found is not a proof** that there is none. It says that nobody took the money.
- **Our hunter is a small one.** It learns which inputs reach new code, and nothing else. A professional would bring a real
  fuzzer.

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

Believing a long computation until somebody contests it is how optimistic rollups work, and Fuel v1 and the first version
of Optimism already settled a dispute in one round. On Stellar,
**[stellar-chronovdf](https://github.com/PhucPM89/stellar-chronovdf)** has two parties with bonds narrow down a dispute
about one fixed computation, step by step. Replaying a large slice of any program directly, so that one transaction ends
the dispute, is something we did not find on Soroban.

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
