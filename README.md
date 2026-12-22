# Kaspa verifier lab

**Let the verifier author define the arithmetic inside the loop.** This Rust lab tests that proposal in a modified Kaspa interpreter. Kaspa Script handles the surrounding checks. A bounded program describes the calculation and a region connects its inputs and outputs. We call this **hybrid execution**. Once a network supports those rules, a new formula that fits them can ship as script bytes. The proof author can do that before anyone writes fast native code for it.

[Illustrated guide](docs/hybrid.md) · [Opcodes](docs/hybrid.md#which-opcodes-are-we-comparing) · [Jets](docs/hybrid.md#why-jets-matter) · [Performance](docs/hybrid.md#how-much-does-generality-cost) · [Size limits](docs/hybrid.md#does-the-transaction-fit)

## Which opcodes does Kaspa have?

| Scope | Instructions relevant to this comparison | What the script specifies |
|---|---|---|
| [Released Kaspa v2.3.0](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/opcodes/mod.rs#L780-L807) | `OpZkPrecompile` (`0xa6`), deprecated for new scripts | A tag selects a built-in verifier for Groth16 or RISC Zero Succinct. |
| [Ross's experimental fork](history/v1/Benchmark.md#experiment) | `OpFieldDot`, `OpFieldBitProduct`, `OpGather` | Call a named vector operation or indexed read. |
| [Our V2 format, also used by V3](current/lab/host.patch) | `OpDefinePlans` (`0xeb`), `OpRegion` (`0xec`) | Supply the gates, then read buffers, run blocks and export results. |

**Our proposal concerns the vector work inside a verifier.** We want authors to define formulas that run over many inputs without adding a new instruction per formula. Neither set of experimental instructions is [available in the release](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/opcodes/mod.rs#L1508-L1526). The Stwo scripts on both sides use seven additional instructions from Ross's fork. Neither calls `OpZkPrecompile`. [See the actual dependencies](docs/hybrid.md#what-the-stwo-scripts-actually-use).

## Why a generic program can stay fast

In Stwo 15, the compiler defines eight arithmetic blocks and calls them 1,306 times. Recognition checks a block when it is installed. Each matching call can then use the same Rust arithmetic routine as the forced native benchmark. The script keeps the full calculation, so the generic evaluator also handles unfamiliar formulas. This is the [jet idea](docs/hybrid.md#why-jets-matter).

![Stwo 15 with host fusion off. The hybrid takes 2.442 ms and the forced control takes 2.388 ms. Both can use the same Rust arithmetic.](docs/figures/dispatch.svg)

## How we check determinism

![The test harness runs one script in reference and auto modes. Both return 28 at 41 ticks and reject at 40.](docs/figures/hybrid.svg)

The diagram shows two selected runs of one Rust test executable. The harness deliberately changes modes. With the same version, configuration, mode and script, the matcher makes the same decision on ARM64 and x86-64. Change one byte of the program and the first gate adds 4 and 7. The result becomes **11** and the compiled evaluator runs the generic plan. [Open the interactive example locally](docs/hybrid.html) or [inspect the Rust tests](current/lab/src/conformance.rs).

## What the experiment buys

We prefer a reusable language when its cost is modest. The block describes the calculation without naming a proof system or vendor. Proof authors still need to express their verifier in that language and fit the transaction limits.

- **Time.** On three full Stwo scripts the compiled generic path took 1.3–5.9% longer than forced native arithmetic in the same region machinery on [macOS ARM64](docs/hybrid.md#how-much-does-generality-cost). Recognition narrowed the gap to 0.3–2.2%. The [archived Linux x86-64 run](current/Benchmark-v3.md#3-isolate-the-execution-effects) was also within 2.3% with recognition. Host fusion was off. These are whole-script measurements. The short WHIR Tower replay took 20.8% longer with recognition than with forced native arithmetic on ARM64.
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
