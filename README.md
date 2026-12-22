# Kaspa verifier lab

Open this directory in local Codex. The current Rust work is in `current/`. Start with [the consensus checklist](DETERMINISM.md) and [the benchmark report](current/Benchmark-v3.md). This is an experiment. Consensus equivalence remains unverified.

## Verify the archive offline

Python 3.10+ with the standard library is sufficient. Run from the extracted project root.

```bash
python3 scripts/verify.py
```

This checks the distribution hashes and inputs, rebuilds all three current tables from saved samples in a temporary directory, and compares the rendered report with the archived version. It does not execute a verifier. After editing code, use Git to track changes and use `--results-only` to skip the distribution-wide checksum. The report renderer includes fixed commentary tied to the original run. Use it only for that snapshot.

## Run the Rust suite

Use x86-64 Linux with Bash, Git, GNU coreutils, GNU sed, tar, a C build toolchain, Python 3.10+, Rustup and access to crates.io or a populated Cargo cache. macOS users can review and check the archive locally and use a Linux VM or remote Linux host for execution. An emulated run is unsuitable for comparison with the original CPU timings.

```bash
rustup toolchain install 1.95.0 --profile minimal
bash scripts/benchmark.sh smoke
bash scripts/benchmark.sh full
```

Each invocation copies the source into a new directory under `runs/` and rebuilds there. Smoke uses one measured repetition per case. Full uses 101. Both include warmups, negative checks, separate allocator passes and a comparison with the reference cases. Set CPU and WHIR_CPU only if you want to pin to available Linux CPUs. The wrapper prints the destination. The output files are `lab/results/summary.csv`, `paired.csv` and `meters.csv` within each run. The Rust toolchain, build caches and crates.io dependency cache are external. Pinned upstream project snapshots are in each iteration's vendor directory.

## Contents

| Path | Purpose |
|---|---|
| [current/README.md](current/README.md) | Code map, sources, licenses and manual reproduction |
| [current/Verifier-results-v3.csv](current/Verifier-results-v3.csv) | Exact user-supplied results, identical to the archived summary |
| current/reference | Raw samples, meter records, translated scripts, WHIR supplement and logs |
| current/lab, current/magnetar, current/whir | Rust source, integration patches, harnesses, proof data and replay inputs |
| [history/v1](history/v1/README.md), [history/v2](history/v2/README.md) | Both prior projects, original results and reports |
| [research](research/Verifier-Instruction-Sets.md) | Original architecture study and workload calculator. The optional calculator fetches a pinned RISC Zero file unless given a local copy |
| checks | Separate one-round Linux rerun, including its log and tables. Use the 101-round archive for performance conclusions |
| [current/Telegram.txt](current/Telegram.txt) | Short public summary |

The three original project ZIPs have been expanded so local Codex can search and compare them directly. Historical references to those ZIP names refer to their corresponding directories here. The top-level checksum list covers the distributed files except the list itself.
