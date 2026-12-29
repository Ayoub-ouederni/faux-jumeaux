# cJSON → Rust: LLM-Assisted Porting of a Security-Critical C Library

Source-code artifacts of a Bachelor's thesis in Computer Engineering on a structured
methodology for **LLM-assisted porting of security-critical C code to idiomatic, safe
Rust**, evaluated on [cJSON](https://github.com/DaveGamble/cJSON) (~3200 LOC, 14
documented CVEs).

Author: **Marco Grassi**

## What this is

The study ports the cJSON core library to Rust **seven times** and compares the results:

- one **manual** baseline (human-written, 100% safe Rust), and
- six **LLM-assisted** portings produced zero-shot by five different models (Kimi is
  run five times as an intra-model variance study).

The large language models here are the **subject of study** — evaluated porting tools,
not authoring assistants. Each porting was generated in an isolated workspace with no
access to the CVE catalog or the literature, then evaluated along four axes:

- **Functional correctness** — original test suite + CVE-specific regression tests
- **Security** — CVE elimination, fuzzing (libFuzzer), Miri (undefined-behaviour check)
- **Idiomaticity** — clippy, Rust patterns (enum, `Option`, `Result`, ownership)
- **Performance** — benchmarks with criterion.rs against the original C

## Portings

| Porting | Model / author | LOC | Tests | Unsafe | Clippy | CVE |
|---|---|---:|---:|:---:|:---:|:---:|
| `porting-manual` | Human (Marco Grassi) | 1338 | 44 | 0 | clean | 14/14 |
| `porting-claude` | Claude Opus 4.6 (Claude Code) | 2216 | 95 | 0 | clean | 14/14 |
| `porting-codex` | GPT-5.4 (Codex CLI, reasoning xhigh) | 1546 | 20 | 0 | clean | 14/14 |
| `porting-gemini` | Gemini 3 Pro Preview (Gemini CLI) | 782 | 6 | 0 | clean | 14/14 |
| `porting-qwen` | Qwen3.5-27B (OpenCode + Ollama, local) | 1345 | 53 | 0 | clean | 14/14 |
| `porting-kimi/run1…run5` | Kimi K2.7-Code (OpenCode + Moonshot) | 1318–1544 | 26–41 | 0 | clean | 14/14 |

Kimi row shows the range over the N=5 variance study; the canonical run (run1, median
LOC) is used in the cross-model tables. Every porting eliminates all 14 CVEs and uses
**zero `unsafe`**.

## Key results

**Security is structural and stable.** All 14 CVE classes (buffer overflows, heap
corruption, use-after-free, NULL dereferences) are eliminated by Rust's type system in
every porting, even though no model knew the CVEs existed. This holds across all five
models — including a local 27B model — and across all five Kimi runs (Miri: 0 undefined
behaviour everywhere).

**Code quality varies.** API completeness, test count, performance, and residual-bug
count differ significantly between models. Rust removes memory-vulnerability *classes*
but not logic bugs: several portings still have logic-level issues (e.g. accepting
overflow-to-infinity, non-reflexive `compare` on duplicate keys, or a safe-Rust panic on
multi-byte input — a denial-of-service, not undefined behaviour).

**Performance** (geometric mean vs the original C `-O3`, post-fix; < 1 = faster than C):

| Operation | Manual | Claude | Codex | Gemini | Qwen | Kimi |
|---|---:|---:|---:|---:|---:|---:|
| Parse | 0.98× | 0.99× | 0.90× | 1.25× | 1.29× | 0.94× |
| Print (formatted) | 0.95× | 0.67× | 0.74× | 0.83× | 1.50× | 0.76× |
| Print (unformatted) | 0.94× | 0.67× | 0.66× | 0.82× | 1.18× | 0.75× |

**Fuzzing**: ~1.7 billion total executions with **zero memory-safety issues**.
Differential fuzzing of the manual vs Claude portings ran **~235M inputs with zero
divergences** after all fixes. Full write-up in
[`evaluation/fuzzing/results/fuzzing-results.md`](evaluation/fuzzing/results/fuzzing-results.md);
cross-model comparison in
[`evaluation/results/llm-porting-comparison.md`](evaluation/results/llm-porting-comparison.md).

## Repository layout

```
original/            Vendored C source of cJSON (upstream MIT, unmodified)
porting-manual/      Manual Rust porting (baseline)
porting-claude/      Claude porting
porting-codex/       Codex (GPT-5.4) porting
porting-gemini/      Gemini porting
porting-qwen/        Qwen (local) porting
porting-kimi/        Kimi porting, 5 independent runs (run1…run5)
evaluation/
  benchmarks/        criterion.rs benchmarks (C vs each porting)
  fuzzing/           libFuzzer harnesses (standalone + differential) + results
  kimi-variance/     N=5 intra-model variance metrics
  results/           Benchmark results and cross-model comparison
```

Each porting is a standalone, dependency-free Cargo library (only the Rust standard
library) with its own `DEVLOG.md`.

## Build & test

Requires a recent Rust toolchain (edition 2024, Rust ≥ 1.85). The porting crates have
no external dependencies.

```bash
# Test a single porting
cd porting-manual        # or porting-claude, porting-codex, porting-gemini,
cargo test               # porting-qwen, porting-kimi/run1 …
cargo clippy -- -W clippy::all

# CVE regression tests
cargo test --test cve_tests
```

Benchmarks (compile the original C via the `cc` crate) and fuzzing:

```bash
cd evaluation/benchmarks && cargo bench
cd evaluation/fuzzing && ./run-fuzzing.sh          # cargo +nightly fuzz
```

## License

The Rust porting code and evaluation harnesses are released under the [MIT License](LICENSE).
The vendored C library under `original/` retains its own upstream MIT license
(`original/LICENSE`).
