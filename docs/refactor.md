# Verifier refactor on 22 December 2026

**Both builds agreed on all 215 benchmark cases.** Peak heap and total bytes allocated matched in every case. The median time change across 26 paired scripts was +0.30% for the scalar reference and −0.35% for V3. Individual scripts moved in both directions.

The [Rust modules](architecture.md#rust-boundaries) separate arithmetic and charging rules, execution choices and Kaspa integration. The [public calls](architecture.md#rust-api-inventory) remain available. Two edge cases changed deliberately to prevent a budget error and misuse of a compiled plan. Consensus deployment remains blocked.

## Behavior

For example, 4 × 7 still produces 28 with a budget of 41 ticks. A limit of 40 still fails before the operands are consumed. The [worked example](../current/REFERENCE.md#one-transaction-at-the-boundary) shows the actual bytes.

| Check | Result |
|---|---|
| Same transaction and budget | All 60 script fingerprints and the separate recognition digest matched the [pinned values](../current/CONFORMANCE.md#fixed-inputs-and-measured-results). The tests covered 362 payload changes, exact limits and limits one unit short. |
| Recognition | 70 configurations at three row counts, with valid and invalid inputs. All 70 polynomial identities and all 12 Z3 models passed. |
| Before and after | All 215 cases matched on scope, sizes, rejection counts, charges and all other fields except time and memory. The 200 primary meter rows matched the archive byte for byte. All 34 generated scripts, traces and DAGs matched. |
| Host installation | The [installer](../current/lab/engine.py) applied the patch to a clean host. Repeating the installation kept identical files. A mismatched host and a partial installation both failed before writing. |

### What the review caught

1. **Dictionary lifetime.** In a draft refactor, switching benchmark modes after installing multiplication and addition returned 11 for inputs 4 and 7. The original returned 28. [The regression test](../current/lab/src/conformance.rs) now exercises both orders. Each evaluator keeps its last successful installation. Ordinary regions prefer the scalar dictionary. The control opcode requires compiled plans.
2. **Budget errors.** Independent review found that a V2 debit past the largest unsigned 64-bit value returned a different error on the compiled path. Lowering a test budget below prior spend could also underflow the scalar subtraction. Both paths now return the vector budget error and preserve prior spend. Original host opcodes retain their error mapping. The [model](../scripts/proofs.py) checks outcome and spend for every 64-bit budget and prior spend under the stated input bounds.
3. **Using a compiled plan as a V1 block.** A plan exposes a block view with physical register indices. Passing that view to V1 could panic or skip the virtual visit limit. The call now returns an invalid arithmetic block error. Use `Machine::run`. Removing the guard in a disposable copy reproduced both failures in [the boundary tests](../current/lab/src/verifier/adapters/boundaries.rs).

The two intentional changes to verifier behavior, items 2 and 3, are isolated in commit `71c9d87`. The structural changes are in `8d9f6c3`. No fixture, fingerprint or archived result was updated.

## Performance

Both builds used Rust 1.95.0 in release mode on the same virtual Apple M3 Max, macOS ARM64, without CPU pinning. The starting revision was `1503001`. The second build used the verifier code in `71c9d87`. A later correction to a test fixture was checked separately. No executable verifier code changed after measurement.

**Full runs.** Each [case](results/refactor.csv) had 101 timed repetitions per build. The median of the 215 per-case changes was −1.03%. Of those, 84 were slower. The range was −19.00% to +25.77%. The 27 V3 rows had a median change of −0.77%. These sequential runs included different workloads and some other compilation during secondary measurements. Treat this as a broad check. A median across cases gives each case equal weight regardless of how long it takes.

**Paired runs.** The full benchmark omits the default scalar interpreter. We separately replayed all 26 archived V2 scripts under both the scalar interpreter and V3, using the same payloads. This covers full Stwo scripts, sections of RISC Zero and SP1, and captured WHIR folds. The live receipt with a native host is outside this comparison.

| Paired execution | Median time change | Range across scripts | Slower scripts |
|---|---:|---:|---:|
| Scalar reference | +0.30% | −3.76% to +4.60% | 15 of 26 |
| V3 | −0.35% | −6.52% to +3.40% | 8 of 26 |

**Positive means slower.** Each pair compares medians from two processes. The launch order alternates by pair. Inside each process the order of modes rotates. After five warmups, each mode runs 101 times for scripts under 5,000 bytes and 10 times for larger scripts. For each script we took the median percentage change over 24 pairs, then the median across scripts. The [first 12 pairs](results/paired.csv) and [second 12 pairs](results/paired-repeat.csv) include every batch. Calculate changes from the two time columns before rounding.

| Selected execution | Before, µs | After, µs | Median paired change | Slower pairs |
|---|---:|---:|---:|---:|
| SP1 Tower batch, separate Ross control script | 2.584 | 2.625 | +1.61% | 14 of 24 |
| SP1 degree-four sumcheck, scalar | 23.896 | 25.125 | +4.60% | 19 of 24 |
| RISC Zero Tower deep, V3 | 17.792 | 18.188 | +3.40% | 17 of 24 |
| Stwo 15, V3 | 2,028.052 | 1,906.052 | −5.88% | 5 of 24 |
| Stwo 21, V3 | 2,667.438 | 2,580.542 | −3.26% | 5 of 24 |
| Stwo 70, V3 | 10,973.646 | 10,644.645 | −4.07% | 5 of 24 |

The time columns are medians of batch medians. Their ratio can differ from the median of the paired ratios. The Ross control was added because it had the largest slowdown in the full run, +25.77%. That magnitude did not repeat. An earlier Stwo-only trial measured V3 changes of +1.75%, +0.22% and +2.01% respectively. Workload order and machine conditions matter. These measurements establish neither a speedup nor a bound on regressions.

**Memory and wire sizes.** Peak incremental live Rust heap and allocation volume matched for every full case and paired script. Heap was measured in separate binaries with three allocator passes. The values exclude the rest of the process. The figures below are bytes in both builds.

| V3 script | Peak heap | Allocation volume | Serialized script | Payload |
|---|---:|---:|---:|---:|
| Stwo 15 | 155,993 | 3,040,358 | 62,938 | 134,256 |
| Stwo 21 | 221,529 | 3,912,080 | 79,620 | 184,808 |
| Stwo 70 | 510,497 | 10,831,817 | 248,145 | 860,264 |

## Portability and release status

| Target | Rust release build | Checks |
|---|---|---|
| macOS ARM64 | 1.95.0 and 1.96.1 | Each passed 175 library tests and 19 contract tests. Both builds reproduced the pinned fingerprints and recognition digest. |
| macOS ARM64 with benchmark feature off | 1.95.0 | All 175 enabled library tests passed with `KASPA_NO_WORD=1`. Both benchmark targets registered zero tests. |
| Linux x86-64 under QEMU | 1.95.0 | All 175 enabled library tests and 19 contract tests passed. The 60 script fingerprints and recognition digest matched ARM64. |

Three existing host timing probes stayed ignored in each library run. On Linux two host tests initially failed to find the upstream JSON fixture. We supplied the pinned file at its compiled path in an isolated directory and reran the entire library suite with the same binary. Rust 1.96.1 reported a future compatibility warning for the existing `block` dependency.

The x86-64 binaries were cross-compiled for `x86_64-unknown-linux-musl` and executed on the same ARM64 Mac. Independent physical x86-64 testing remains open. The [earlier hosted run](https://github.com/reshmem/rk-verifier-lab/actions/runs/51107826770) was blocked by account billing. These results come from local runs. The [proof checklist](../current/REFERENCE.md#what-a-proof-still-has-to-show) also requires implementation-level equivalence for fusion and recognition, complete pricing and external review. A matching corpus cannot establish universal consensus determinism.

## Reproduce the measurements

Run the [full benchmark](../README.md#run-the-checks) on each revision with identical toolchain and machine settings. Keep the two generated workspaces. From the refactored checkout, set `before` and `after` to the directories printed by those runs.

```bash
python3 scripts/compare_runs.py "$before" "$after" > comparison.csv
python3 scripts/replay.py "$before" "$after" > paired.csv
python3 scripts/replay.py "$before" "$after" > paired-repeat.csv
```

[The comparison](../scripts/compare_runs.py) checks the archive, pinned fingerprints, meter bytes, matched repetition counts and the other columns outside time and memory before writing timings. [The replay](../scripts/replay.py) adds temporary test targets to each generated Cargo workspace, calls the original [measurement function](../current/lab/src/driver.rs) and removes those targets after building. It checks charges before reporting times. The [test body](../scripts/replay.rs) runs outside the shipped library.
