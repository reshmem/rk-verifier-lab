# What the verifier checks establish

**Consensus deployment stays blocked.** The reference interpreter defines the lab answer. The comparisons below can disqualify an optimized implementation. A pass only covers the stated cases.

This page records the initial checks through commit `1503001` on 22 December 2026. See the [refactor report](../docs/refactor.md) for the later behavior, time and heap comparisons. Both records are separate from the original 101-round archive.

## Reproduce

```bash
python3 scripts/verify.py --results-only
bash scripts/benchmark.sh conformance
python3 scripts/proofs.py
bash scripts/benchmark.sh smoke
```

The runner prints a new directory for every invocation. Its `lab/results/conformance.sha256` must match [the tracked fingerprints](lab/conformance.sha256). The Z3 step requires the `z3` executable. See [the reference rules](REFERENCE.md) for the measurement boundaries and the proof still required.

The [GitHub workflow](../.github/workflows/verifier.yml) runs the x86-64 smoke suite on pushes to main and pull requests. A manual run also starts ARM64 conformance on the same revision. Both jobs check the reported architecture, compare their output against the same tracked file and save the logs and fingerprints. The Linux runner labels follow the [GitHub runner table](https://docs.github.com/en/actions/reference/runners/github-hosted-runners#standard-github-hosted-runners-for-private-repositories).

## What changes between runs?

The [hybrid example test](lab/src/conformance.rs) runs one Rust binary with fresh interpreter instances. It fixes the script and budget and deliberately selects different [modes](lab/src/verifier/application/mod.rs). With host fusion off, `reference` evaluates the gates directly, `v2` uses the generic compiled plan and `auto` enables matching. With fusion on, `v2_fused` and `v3` differ in recognition. The script cannot choose a mode.

The test also repeats each of those five modes twice per example and budget. At 41 ticks only `auto` and `v3` attempt native Dot for the exact dot product. At 40 ticks no routine runs, even if installation found a match. The test checks attempts separately from observable equivalence. Repeating one mode tests repeatability on that build. Cross-target checks and the proof obligation remain separate.

The separate `stwo_opcode_contract` checks the instruction counts of the archived [Stwo scripts](../docs/hybrid.md#what-the-stwo-scripts-actually-use) in both formats. It runs each hybrid script in `auto` to check native attempts, vector calls, indexed reads and the absence of host fusion. These checks describe the fixtures. They place no minimum hit rate on other programs.

## Fixed inputs and measured results

The archive import is Git commit `467138b`. All 823 file checks passed before editing. Reconstruction reproduced 215 archived cases, 21,715 timing samples, all three tables and the archived report.

| Check | Coverage | Evidence |
|---|---|---|
| Original wire | 31 scripts. Compare Ross, scalar reference, transparent fusion and binary dispatch. | [Driver](lab/src/driver.rs) and [mode lists](lab/src/conformance.rs) |
| Hybrid wire | 26 archived V2 scripts and 3 direct Stwo scripts. Six labels cover five execution paths. On fixed bytes `direct` uses the same execution path as `v3`. | [Archived bytecode](reference/) and [WHIR supplement](reference/whir/) |
| Modified payloads | 362 one-byte changes at the benchmark offsets, under the same permissive budgets as the valid pass | [Mutation offsets](lab/src/driver.rs) |
| Budget boundaries | Each valid case also runs at its own exact host and vector charges. Each nonzero limit is then reduced independently by one. | [Budget checks](lab/src/conformance.rs) |
| Recognition algebra | 70 active-step polynomial identities across 60 distinct descriptors | [Independent expansion](../scripts/identities.py) |
| Recognition execution | 70 configurations with 1, 3 and 9 rows per configuration. Compare 210 valid scripts and 210 invalid scripts, including a noncanonical final word under a zero selector. | [Recognition contract](lab/src/conformance.rs) |
| Arithmetic and fusion | Twelve Z3 checks, each requiring a satisfiable domain and no counterexample to the modeled claim | [Models](../scripts/proofs.py) |

The 60 corpus fingerprints each include the valid execution and all specified changes for that script. The SHA-256 of the complete fingerprint file is `6416e439151387cba5f0b07458bb9c33b4ba89799e7a56a6fbc5907873f29554`. This is a test snapshot tied to the pinned error representation.

The separate recognition test hashes the generated descriptors, scripts and reference observations. Its pinned SHA-256 is `562cd1310364ad578cf47c6352ad2496bc0cb8dde33f335f860b147688118040`. For each valid case the test requires a V3 match. The counter records a dispatch attempt. A native error can still cause fallback. The test compares the resulting execution against the scalar rules.

## Initial checks through 1503001

| Environment | Result |
|---|---|
| Native macOS ARM64, Rust 1.95.0 and 1.96.1, release | On each build all 170 enabled host tests and 15 lab contract tests passed. Three host timing tests stayed ignored. Both corpus fingerprint files matched the tracked file byte for byte. Both recognition digests matched. |
| Native macOS ARM64, Rust 1.95.0, feature disabled | Both integration targets built with zero benchmark tests. The host tests passed even with the old environment override set. |
| Native macOS ARM64, Rust 1.95.0, one measured repetition | All 215 archived cases and 34 generated files matched. A separate byte comparison of all 200 meter rows passed, including dispatch counts. |
| Emulated Linux x86-64, Rust 1.95.0, release | All 15 lab contracts passed across two runs with unchanged verifier code. The corpus file and recognition digest matched ARM64. The host suite and timing harness were outside this comparison. |
| Local mathematical checks | All 70 polynomial identities and 12 checks with Z3 5.5.0 passed. |

The Linux test executable was cross-compiled for `x86_64-unknown-linux-musl` and run inside QEMU on the same ARM64 Mac. The corpus ran before the extra recognition test was added. The remaining contracts ran together on the updated test binary. Independent physical x86-64 validation is still open. [The initial GitHub Actions job](https://github.com/reshmem/rk-verifier-lab/actions/runs/51100834714) could not start because of the account's billing or spending limit.

The runner automates the host library tests without `lab-bench`, then builds both benchmark targets with the feature and runs the contracts. The separate feature-disabled integration build used the same assembled workspace under `rk/`.

```bash
KASPA_NO_WORD=1 cargo test --locked --release -p kaspa-txscript --lib --test hybrid_time --test hybrid_mem
```

## What changed when the checks disagreed

1. **Fusion.** The script `00 54 b8` asks for the first four bytes of an empty payload. Ross returned `OutOfBoundsSubstring(0, 4, 0)`. Fusion returned `InvalidState("invalid fused operand")`. [Fusion](lab/src/verifier/adapters/fusion.rs) now stages charges and reads operands without removing them. On a failed attempt the original parser handles the operation.
2. **Automatic recognition.** A zero selector still requires canonical residues. Supplying the modulus as a factor produced a different error in the host routine. [Recognized dispatch](lab/src/verifier/adapters/region.rs) now lets the bytecode evaluator determine rejection after a native error, without a second charge.
3. **Activation.** The unmodified host test expected a reserved opcode. The original integration had already tried to pop its operand. [The assembly script](lab/engine.py) now requires explicit activation and retains the host tests for all five reserved bytes. The benchmark feature enables experimental mode selection, region tracing and setting the initial guard counter for boundary checks.
4. **Prices.** The measurement patch read a process environment variable that could change field prices. The generated engine now derives the schedule from the pinned descriptor rules. Disabling word dispatch leaves those prices intact.

## Review scope and current source locations

```text
current/lab/
├── engine.py, host.patch, bench.sh    assemble and test the pinned host
└── src/
    ├── verifier/
    │   ├── domain/                    block limits and resource charges
    │   ├── application/               mode selection and plan compilation
    │   └── adapters/                  scalar reference, Kaspa and candidates
    └── driver.rs, conformance.rs      transaction setup and comparisons
scripts/
├── identities.py, proofs.py    algebra and Z3 models
└── benchmark.sh                isolated runs
```

| Name in the code | Reuse and purpose |
|---|---|
| Existing `Block`, `Work`, `Stack`, `StackEntry` and `TxScriptError` | Reuse the lab and host types. The reference decoder, arithmetic and buffer operations are independent of the optimized implementations. |
| New test-only `Observation` | The existing benchmark rows omit stack bytes and errors. This record keeps them together with region exports, the verdict and resource counters for exact comparison. |
| `EngineContext::with_verifier_lab(self) -> Self` | Use the host context to choose the active instruction set independently of hardware, script bytes and optimizer selection. |
| `Work.reference` and `bench_mode(&mut self, mode: &str, limit: u64)` | Use the existing mode selector in the benchmark build. The new default selects the scalar interpreter. |
| `region_trace` and `bench_guard_used(&mut self, used: u64)` | Test hooks expose region exports and set the guard near its limit without executing billions of operations. |

Independent source review covered the reference and fast paths, activation, integration tests and the scope of the proof claims. It identified the control-opcode mismatch, an unguarded benchmark test build, overly tight limits on modified inputs and incomplete activation isolation. Regression checks now cover those cases.

The suite observes region exports and stack contents at the host boundary. The alternate stack is normally cleared there. It does not compare every internal state transition. The native Open Magnetar verifier and native receipt host are separate experiments. The corpus covers the script portions identified above. Outstanding work includes a complete price schedule, implementation-level proofs, broader invalid inputs, independent physical machines and external consensus review.
