# Kaspa verifier lab

**Consensus determinism is mandatory.** The [reference interpreter](current/lab/src/verifier/adapters/reference.rs) defines the hybrid result. Optimizations are confined to an explicit benchmark build. No consensus release is approved.

[Reference rules and worked example](current/REFERENCE.md) · [Checks and gaps](current/CONFORMANCE.md) · [Consensus checklist](DETERMINISM.md)

[Refactor behavior and performance](docs/refactor.md) · [Verifier architecture](docs/architecture.md) · [Glossary](GLOSSARY.md) · [Execution rules and implementation choices](docs/adr/0001-verifier-execution.md)

## Where V3 lives

[Version 3](current/) runs the V2 bytes. [Fusion](current/lab/src/verifier/adapters/fusion.rs) executes groups of original script instructions together. [Automatic recognition](current/lab/src/verifier/adapters/recognition.rs) compares a complete program descriptor before trying a native routine. [The V3 benchmark](current/Benchmark-v3.md) describes the archived implementation. The [before and after measurements](docs/refactor.md#performance) use the same scripts, payloads and budgets on both builds.

## Run the checks

From the project root, use Python 3.10+, Bash, Git, tar, sha256sum, a C toolchain and Rustup. Cargo needs crates.io or a populated cache. The optional model checks use the Z3 command-line tool.

```bash
python3 scripts/verify.py --results-only
rustup toolchain install 1.95.0 --profile minimal
bash scripts/benchmark.sh conformance
python3 scripts/proofs.py
```

Conformance checks the program identities, the pinned host tests and the same-byte comparisons, including fixed fingerprints. Smoke and full run those checks before measuring. For comparable performance data use one matched full run on native x86-64 Linux. Leave CPU pinning unset on macOS.

```bash
bash scripts/benchmark.sh smoke
bash scripts/benchmark.sh full
```

Each benchmark invocation copies the source into a new directory under `runs/` and rebuilds there. Smoke uses one measured repetition per case. Full uses 101. Both include warmups, negative checks, separate allocator passes and a comparison with the reference cases. Set CPU and WHIR_CPU only if you want to pin to available Linux CPUs. The wrapper prints the destination. The output files are `lab/results/summary.csv`, `paired.csv` and `meters.csv` within each run. The Rust toolchain, build caches and crates.io dependency cache are external. Pinned upstream project snapshots are in each iteration's vendor directory.

## Verify the unmodified import

The original distribution checksum list remains pinned to commit `467138b`. To check every original file without touching the working tree, run the following commands.

```bash
archive=$(mktemp -d)
git archive 467138b | tar -x -C "$archive"
(cd "$archive" && python3 scripts/verify.py)
```

On the development branch, `--results-only` checks the inputs and reconstructs the three saved tables and original report. It does not execute Rust. The archived commentary applies only to the original run.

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
