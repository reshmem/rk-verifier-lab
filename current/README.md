# Verifier lab 3

Read Benchmark-v3.md for the measurements and Telegram.txt for the short version. The full results and raw observations are under reference. This Rust prototype uses a modified Kaspa transaction interpreter, a separate binary DAG adapter for Open Magnetar, and Plonky3 WHIR. These are research programs. Never run this interpreter as a consensus node.

The [opcode comparison](../docs/hybrid.md#which-opcodes-are-we-comparing) separates the released Kaspa interpreter, the pinned Ross fork and this lab. Neither version of the three Stwo scripts calls `OpZkPrecompile`. Both rely on other experimental instructions in the fork.

Start with the [illustrated hybrid guide](../docs/hybrid.md) for the arithmetic graphs, native routines, execution costs and script sizes. For development start at [the reference semantics](REFERENCE.md) and [conformance results](CONFORMANCE.md). The [root instructions](../README.md) build a clean, disposable workspace. The code map below describes the archived experiments. The independent interpreter now lives in `lab/src/verifier/adapters/reference.rs`, with tests in `lab/src/conformance.rs`.

## Reproduce on x86-64 Linux

Install Git, Python 3.10 or newer, tar, GNU coreutils, a C build toolchain, Rustup, and access to crates.io or a populated Cargo cache. The example pins the single test thread. Omit CPU and WHIR_CPU on hosts that do not allow these logical CPUs. All scripts use relative paths from the extracted directory.

```bash
rustup toolchain install 1.95.0 --profile minimal
CPU=2 WHIR_CPU=6 N=101 bash all.sh
```

Use N=1 for a shorter smoke run. The default is 101 measured rounds per case and three separately instrumented memory repetitions. There are five warmup rounds per case. Run all.sh for the complete result. The main script run.sh runs just the 200 primary cases, then whir/run.sh adds 15. The second script builds the pinned WHIR example, regenerates the proof deterministically, checks the proof and captured fold data byte for byte, and runs both fold encodings. It also runs a second receipt and polynomial control in the shared harness. Those duplicate controls are excluded from the merged tables.

Fresh samples and summary.csv, paired.csv and meters.csv go in lab/results. Additional WHIR samples go in whir/results. The archive keeps the original observations under reference, including the small generated V2 and direct scripts. The unchanged Ross bytecode is in lab/fixtures. Copy the project to a fresh directory when changing integration patches. The benchmark does not need a prover for the archived Kaspa or Open Magnetar fixtures.

## Code map

- [Verifier architecture](../docs/architecture.md) maps the code under `lab/src/verifier`. Domain rules bound arithmetic blocks and meter work. Application code selects a strategy and compiles plans. Rust adapters integrate the host, scalar reference and candidate implementations.
- [The installer](lab/engine.py) checks and applies the [host patch](lab/host.patch) before copying the Rust modules into the pinned interpreter. Use a fresh workspace when the host patch changes. The public Rust paths remain `kaspa_txscript::block`, `block::fast` and `fusion::Work`.
- lab/src/regions.rs lowers straight-line buffer operations, optionally using typed source events. lab/sources.py and lab/sources.sh regenerate the typed Stwo inputs and SP1 exports. lab/lean.py exports the leanVM equality check, fold weights and row fold from the supplied rate-four verifier values. The checked-in .ir records contain a u32 little-endian host-fragment length, the host bytes, then left width, right width and mask flag as bytes. A final host fragment terminates the stream.
- lab/src/driver.rs and receipt.rs perform comparisons and negative tests. lab/src/memory.rs implements the allocator used only in separate memory binaries. lab/summary.py validates and joins the raw observations. whir/merge.py folds in the supplemental native proof and query rows. The run log is sanitized to remove build directory names.
- magnetar/adapter.rs and bench.rs instrument the upstream verifier. The scripts under magnetar apply the changes in a freshly unpacked copy. lab/binary.py regenerates a Ross program that replays all captured interpolation claims. The stand-alone replay includes outputs as checked witness values. The live callback instead computes verifier outputs at runtime.
- The optional regen.sh after all.sh regenerates the new script fixtures and validates hashes. The Open Magnetar guests and proof files are already supplied. For optional regeneration use a separate directory with the original tarball unpacked into mag, a release build of om, and Python ziglang 0.14.1. Run magnetar/guest.sh from that directory. It writes to mag/bench.
- Vendor hashes are in vendor/SHA256SUMS. The original 96 archived fixture assets are checked by lab/original.sha256. The new manifest adds SP1, leanVM, the typed Stwo exports and binary replay inputs. Two Open Magnetar ELFs and their instances, keys and proofs are pinned under magnetar/bench. The native WHIR proof is whir/proof.postcard.

## Source and license notes

The Rust host and original verifier assets are from [RossKU/rusty-kaspa](https://github.com/RossKU/rusty-kaspa/tree/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd), distributed with its ISC license. Source generators, measurements and fixture methodology are adapted from [RossKU/pqhf](https://github.com/RossKU/pqhf/tree/7d7e10a3f2b23bd75e4b72ae5e067be8e4a524c6) under CC BY 4.0. License copies are in vendor. This project adds compiler frontends, execution paths, budgets, checks, guest proofs and timing harnesses.

[Open Magnetar](https://github.com/Lulzx/open-magnetar) is an independent implementation of the Magnetar design, distributed under MIT or Apache 2.0. The upstream snapshot and licenses are in vendor/open-magnetar.tar.gz. [Plonky3 p3-whir 0.7.0](https://docs.rs/p3-whir/0.7.0/p3_whir/) is distributed under MIT or Apache 2.0. The vendored crate, supplemented lockfile and changes to the example are included. The example uses an explicit p3-koala-bear dependency. The adapters and measurements are local experiments, without upstream endorsement.
