# Kaspa verifier lab

**Can a verifier change its math without asking every node to upgrade?** This Rust lab tests one answer. **Hybrid execution** keeps transaction checks in Kaspa Script and lets the verifier supply bounded arithmetic programs. The programs describe both the math and how to move data. Nodes can evaluate them directly. A node that recognizes an exact calculation may also use faster native code.

[Illustrated guide](docs/hybrid.md) · [How jets work](docs/hybrid.md#why-jets-matter) · [Performance](docs/hybrid.md#how-much-does-generality-cost) · [Script sizes](docs/hybrid.md#does-sending-the-program-make-scripts-bigger) · [Transaction fit](docs/hybrid.md#does-the-transaction-fit)

![Two nodes run the same script. Both return 28 for 41 ticks and both fail at 40.](docs/figures/hybrid.svg)

Change one byte in that example and the first gate adds 4 and 7. The answer becomes **11**. The native Dot routine no longer applies. The generic evaluator already handles the new program. [Download the interactive example](docs/hybrid.html) and open it locally to change the gates, the budget and recognition. The [Rust tests](current/lab/src/conformance.rs) check the expected results.

## What the experiment buys

We prefer a reusable language when its cost is modest. The block describes the calculation without naming a proof system or vendor. Proof authors still need to express their verifier in that language and fit the transaction limits.

- **Time.** On three full Stwo scripts the compiled generic path took 1.3–5.9% longer than forced native arithmetic in the same region machinery. Recognition narrowed the gap to 0.3–2.2%. Host fusion was off. Some short workloads cost much more.
- **Space.** The three Stwo scripts shrank by 2.6–3.1% against Ross's original scripts. The other 24 matched cases grew. All three hybrid Stwo signature scripts fit the host snapshot’s length limit. With payload and transaction overhead, only Stwo 15 fits its block size budget.

## Where V3 lives

[V2](current/REFERENCE.md#decode-and-execute-v2) defines the script bytes. [V3](current/) runs those same bytes with [automatic recognition](current/lab/src/verifier/adapters/recognition.rs) and [host fusion](current/lab/src/verifier/adapters/fusion.rs). Fusion groups adjacent Script instructions. It also works on the original Ross scripts. It is an independent optimization.

**Consensus determinism is mandatory.** The [reference interpreter](current/lab/src/verifier/adapters/reference.rs) defines the required result. The optimized modes require an explicit benchmark build. The lab has no approval for consensus use.

[Reference rules](current/REFERENCE.md) · [Checks and gaps](current/CONFORMANCE.md) · [Consensus checklist](DETERMINISM.md) · [Archived V3 benchmark](current/Benchmark-v3.md)

[Repository structure](docs/architecture.md#rust-boundaries) · [Refactor behavior and performance](docs/refactor.md) · [Glossary](GLOSSARY.md) · [Execution rules and implementation choices](docs/adr/0001-verifier-execution.md)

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
