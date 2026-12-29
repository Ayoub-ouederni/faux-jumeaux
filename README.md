# Faux Jumeaux

**A Stellar contract that runs two versions of a program and pays whoever makes them disagree.**

An AI rewrote your C library in Rust and every test passes. Does it really behave the same? This contract contains a small RISC-V processor: it runs the original and the rewrite on the same input, in one transaction. If the outputs differ, the finder is paid from the money held back on the job.

**Who it is for:** anyone who receives an AI-made port and has to decide whether to pay for it.

## Status

Work in progress for [Stellar Hacks: Full Orbit](https://dorahacks.io/hackathon/stellar-hacks-full-orbit/detail) (December 2026). Nothing is deployed yet. This page will list the contract IDs, the transactions and the one command that runs the demo.

## License

Apache-2.0, see [LICENSE](LICENSE).
