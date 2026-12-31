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
[A recent study re-tested eleven published AI translators from C to Rust](https://arxiv.org/abs/2611.23839) by comparing the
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
are one answer, and invalid UTF-8 and `\u0000` are left out. Even so, each of the ten parts from cJSON on some text. Trying
texts made at random, it takes 5 to 80 of them to find the first (medians of twelve draws, `node tools/hunters.mjs`).

![Ten gentlemen with bowler hats and numbers, one for each rewrite of cJSON. Those who answer something else than the original have stepped forward; under each one, a text on which it differs.](docs/lineup.jpg)

| Text | cJSON | One of the rewrites |
|---|---|---|
| `"中"` | `"中"` | `"ä¸­"` |
| `01` | `1` | `0` |
| `1e400` | `null` | `inf`, which is not JSON |
| `nulé` | refuses | crashes |
| `1e` | `1` | refuses. Here the original is the careless one |

These are differences, not bugs: the rewrites aimed at good Rust rather than at a perfect copy, and the thesis had already
reported several of them. One or five tries per model also say nothing about which AI is best, so we do not rank them.

Two other rewrites made with AI hold: [jsmn-rs](https://github.com/Benjmhart/jsmn-rs), whose README says so, and
picohttpparser-rs, whose [first commit](https://github.com/Benjmhart/picohttpparser-rs/commit/8d743405) is co-signed by an
AI. They gave the same answers as their originals to four million random inputs each (`node tools/hunters.mjs twins`).
On the test network, nobody disputed the pacts about them, and the author's side was paid in full (with accounts of
ours: nobody named here has anything to do with this demo).

## On the test network

Contract
[`CCC4RNSLPZ2MJIFELQ7YX4EHYYMDK3CYZ5SI52RFGYWK6CSLFOSP5MVE`](https://stellar.expert/explorer/testnet/contract/CCC4RNSLPZ2MJIFELQ7YX4EHYYMDK3CYZ5SI52RFGYWK6CSLFOSP5MVE),
running exactly [`js/contract.wasm`](js/contract.wasm). It has no owner and cannot be upgraded.

| What happened | The contract said |
|---|---|
| A rectangle inside the picture | [`Same`](https://stellar.expert/explorer/testnet/tx/1298855caf1ab1601f8fa7e330dc03347dc1093cc4286e32abfa42c0f2c360a4) |
| A rectangle that sticks out: 50 XLM to the finder, 50 back to the client | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/51e5fe5f87104c5804c4e5ad186a10d3b9d0444e555f381af1f827609fcdc543) |
| The same one, against the corrected port | [`Same`](https://stellar.expert/explorer/testnet/tx/4913086f01916f3df7d5434a297d2ef93e8e9cd23b170f69266b6c3c511a7b82) |
| A GIF of 100 × 100 pixels, decoded twice in one transaction (265 million of the 400 million instructions allowed) | [`Same`](https://stellar.expert/explorer/testnet/tx/c0bf06cc495a8bd87303f888e9c4bd5be8cbf61bd1f0f20001a650a00e9745f4) |
| A GIF of 320 × 200 pixels, judged over several transactions; this is the last | [`Same`](https://stellar.expert/explorer/testnet/tx/b7dbbc24453f79e791476cab1b6d31966927cfc201ee2cdd1326ef4670fb3107) |
| A finder who cannot receive USDC yet wins 5: the contract keeps them in their name | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/62d49ab5d60e773decf7fc6105971322447737a6d1c18856829713d3738a8ec0), then [collected](https://stellar.expert/explorer/testnet/tx/b3e3d2be13183b25411c34a669125499771ef21ae9ec7e6b6b95e4a083f20620) |
| cJSON and one of its ten rewrites, on `1e400`: 5 XLM to the finder. The nine others were paid for too | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/dc4c28ac365572ee37b6a1ae4ede7baedae418b0ad116e05c76bed8d06c7a7d6) |
| Nobody separated jsmn from jsmn-rs in time: the author gets the 100 XLM | [`release`](https://stellar.expert/explorer/testnet/tx/789eee45d9fdbb2509d4335b9526273a488d906d8a4bb8ed7bf072dccb4ce3cb) |
| A film: 1.16 billion steps, 2,296 fingerprints, 20 XLM put down. Nobody could prove the claim false, and the finder got 50 XLM | [`DifferentOutput`](https://stellar.expert/explorer/testnet/tx/0a443c82cc3b7f41e7c857707633ef284b22d36d63e1406582a2a759feb3e5f9), then [paid](https://stellar.expert/explorer/testnet/tx/a190082b458ede401dd36a7717b8109f14cfad3e2a805d310d96bdf8e06d8320) |
| Somebody doubts a slice of it; the contract replays that slice | [it was true](https://stellar.expert/explorer/testnet/tx/208c9d23c6b619b74584dd04580f2a63d5fb9ec9a0387a6987c9b6ba89dce26f) |
| A liar claims that the corrected port differs too | [it was false](https://stellar.expert/explorer/testnet/tx/f65077db812df8adbc7948eb1f0eaf93d2c336699fe5978cc563f6572795a5ae): the 20 XLM are lost |
| Somebody lies in a claim to take the prize from whoever comes next. The next finder has to wait, and looks at it | [it was false](https://stellar.expert/explorer/testnet/tx/7c0431ca519b133a5c5e0accaa84bdc1ba848d82e73dea642ebfd0933063dce6): the finder gets half of the bond, then [the prize and the other half](https://stellar.expert/explorer/testnet/tx/e95435741a0490fd14b82843d9e92c3b18246ffb1ec7ec4ccbe262b124d089d9) |
| A port that needs 3.5 times the memory of the original, in a pact that allows twice | [paid](https://stellar.expert/explorer/testnet/tx/ba50637cfe082282ecf86f0062ee9e4c99b1cdbb9bf1cec093056f9f8170c86c) |
| A rewrite that never answers | [`RewriteTooSlow`](https://stellar.expert/explorer/testnet/tx/53937e809277c7f7ca7ab82aa4a941482e658605bec1a10e8eff951ace626147) |
| A rewrite that replaces its own code | [`RewriteCrashed`](https://stellar.expert/explorer/testnet/tx/999d16dba62d7d44057fb8553a96c2c31738808e7ac42198df3f9f2acaae2051) |
| A file of 48 bytes that announces 400 million pixels, to fake a difference | [`OriginalOutOfMemory`](https://stellar.expert/explorer/testnet/tx/85315a87228870a16bbc5649da5f1cc70aeac0a7dcccf956f00eb9f86cd04534) |
| A claim copied from somebody else | [`NoSuchCommitment`](https://stellar.expert/explorer/testnet/tx/141dfc088db14aa1062583ad8b5dd48274ab21d57c649b601a0bb7a1fecca4f6) |
| The same difference, claimed twice | [`AlreadyPaid`](https://stellar.expert/explorer/testnet/tx/b5fc6259c55eb19c5443a729402753b9580dece356b5daa4704c0403b5a21f55) |

A verdict, even "no", is recorded by a transaction that succeeds. A call that breaks a rule fails, and the details of the
transaction give the number of the error: 32 is `NoSuchCommitment`, 23 is `AlreadyPaid`, and
[`error.rs`](crates/contract/src/error.rs) has them all.

All of them are in [`deployments/evidence.json`](deployments/evidence.json). `node check.mjs` reads them back from the
network. Judging the rectangle cost 0.002 XLM in fees, the 100 × 100 GIF 0.01 XLM, and the whole claim about the film
0.44 XLM.

## Check it yourself

| Command | What it proves | Needs |
|---|---|---|
| `node check.mjs` | The 84 compiled programs match their hashes; the processor passes 50 of the 51 official RISC-V tests (the last one rewrites its own code, which is forbidden here); the film takes its billion steps; the contract online is the one in this folder and rules as this computer does; the transactions above succeeded or failed as we say, and their inputs, judged again, give the same verdicts and the same fingerprints | Node, 20 seconds |
| `npm test` | The machine, the hunter, the network code, and the tools for coding agents: among others, that no money moves without a yes | Node |
| `cargo test` | 116 tests of the contract and the processor: every verdict, every refusal, money in equals money out after thousands of random calls, random programs against a second processor | Rust 1.101.0 |
| `node tests/sail.mjs` | The processor does what [the official model of RISC-V](https://github.com/riscv/sail-riscv) does, on our programs and on thousands of random ones | Rust, three minutes, downloads Zig and the model |
| `node tools/hunters.mjs` | What our hunter finds, and how fast. With `twins`: four million inputs on each of the two rewrites that hold | Node, two minutes, then five |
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
more, up to a billion steps of the original, a pact may take long claims. The finder runs both programs at home, puts
down a bond, and lists a fingerprint of the whole machine (registers, memory, output) every 600,000 steps or so. From
then on anybody may contest one slice, and the contract replays it, alone, in one transaction. If the fingerprint was
false, the claim is dead. Half of the bond goes to whoever contested, and the other half stays in the pact, for whoever
gets its money in the end. If nobody proves anything in the time the pact gives, the finder is paid. Until that is
settled, however late, the author cannot leave with the money.

A contest is announced first, like a claim, and the announcement covers the proof: nobody can copy one on its way.

There is no long exchange between accuser and accused: one honest checker, one slice, one answer. For this to be safe,
every slice must fit in a transaction, whatever the program does. We made them as expensive as we could, and the dearest
took [366 of the 400 million instructions
allowed](https://stellar.expert/explorer/testnet/tx/98146cb5df5ec1976c2bdcfc5d9b025e1b0ecaef4bcb4fcacb223c44665144d4),
on the test network ([`dearest.rs`](crates/contract/tests/dearest.rs)).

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

[`template/`](template/README.md) goes from two C files to a paid pact in five commands. The rewrite may be in Rust too: a
`.rs` file or a `Cargo.toml`. The part you write is a short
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

It listens to the contract and hunts in every open pact, starting from the words it finds inside the two programs. It
claims the differences it meets, checks the long claims of others and contests the false ones. Left alone for a minute
and a half with two pacts on the test network, it [won the
first](https://stellar.expert/explorer/testnet/tx/fdcf09332136311db302415ce643cb92d85fb9311527ea563d3e09c8c63bd1a6) and
[caught a
liar](https://stellar.expert/explorer/testnet/tx/16408cad443c1fb2463eab9c58587351bbd41d1aa7b1838bd9655e7579119788) in
the second.

## While an AI rewrites the code

Claude Code can hunt while it works. Open this folder with it, accept the `faux-jumeaux` server of
[`.mcp.json`](.mcp.json), and say:

> Rewrite this function in Rust, then look for a difference with the original until you find none.

The server, [`mcp.mjs`](mcp.mjs), starts with Node alone. It gives the agent the commands of `fj.mjs` as tools: `compile`,
`compare`, `hunt` and `read_pact`. Each difference comes back with the exact input and both answers. A
[skill](.claude/skills/faux-jumeaux/SKILL.md) tells the agent how to go about it: hunt, fix the cause, keep the input, start
again, and say "nothing found in so many inputs", never "identical". Compiling Rust needs
[rustup](https://rustup.rs) and `rustup toolchain install 1.101.0 --component rust-src`; comparing and hunting do not.

**In another project**, from its folder: `claude mcp add faux-jumeaux -- node /path/to/faux-jumeaux/mcp.mjs`, and copy the skill
into its `.claude/skills`. Any other application that speaks [MCP](https://modelcontextprotocol.io) can use the same command.

**Money waits for you.** `open_pact`, `accept_pact` and `claim_pact` prepare a transaction of the test network and show it in
a dialog of your application. Nothing leaves before you say yes, a yes serves once, and nothing leaves if what was shown has
changed since. Without a dialog you get the command to type yourself. This guards against haste, not against malice: an agent that
may run any command in your terminal could also run `node fj.mjs open`. The skill forbids it; only the permissions
you give the agent prevent it.

**At each change, on GitHub.** [`action.yml`](action.yml) compiles both versions, hunts, and fails if they differ, with both
answers in the summary and the input kept. [`template/hunt.yml`](template/hunt.yml) is the file to copy. Here
[it runs](.github/workflows/hunt.yml) on giflib-rs: the corrected version must hold, and the published one must be caught.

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
- **A long claim needs somebody to check it.** One honest checker is enough, and none is not: a lie that nobody contests
  in time is paid, even if somebody shows a true difference right after. The author has a reason to check, and so does a
  finder: an author could lie in an earlier claim, from another account, to take the prize back. `node fj.mjs contest`
  does the work, and `claim`, `settle` and `watch` do it by themselves while they wait. A real pact should leave days for
  it, not the two to twenty minutes of the demo.
- **The bond is all a liar can lose**, so it has to hurt. Those who contest themselves before anybody else does save half
  of it. The other half goes to the finder they wanted to rob; it only comes back to an author who lied for nothing,
  because nobody found a difference.
- **A network that keeps contests out** would let a lie through. One of them can fill more than half a ledger.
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

**For the agent that rewrites the code**, two projects came first, and do more than we do on that side.
[Rust Anything](https://github.com/erkamyaman/rust-anything) records what the original answers, replays it against the Rust
port, fuzzes both and gives the agent a gate to pass, with an MCP server, a skill and a GitHub action.
[rra](https://github.com/juanpiarnay/rra) does it call by call, plants mistakes to test the tests, and keeps a journal that a
person signs. If you own both the code and the port, start with them. They run on the machine of one of the parties, who
then has to be believed. We found nothing in them about two parties, or money. That is the part we add: the search happens
on your computer, but the verdict comes from a contract that neither side controls, and that pays.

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
| [`mcp.mjs`](mcp.mjs), [`action.yml`](action.yml) | The same commands for coding agents, and for GitHub |
| [`deployments`](deployments) | Where the contract is, and the transactions |

If the test network is reset, `node tools/deploy.mjs` puts everything back, and the page does it by itself.
Working with a coding agent? See [AGENTS.md](AGENTS.md).

## Licence

Apache-2.0. The third-party code keeps its own licences: see [NOTICE](NOTICE).
