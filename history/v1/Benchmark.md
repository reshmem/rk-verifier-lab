# Rust verifier benchmark · 22 December 2026

**Keep efficient indexed reads in the next prototype.** With optimized arithmetic, Ross's three opcodes were fastest on every complete Stwo fixture. Substituting a programmable arithmetic block for Dot and BitProduct added 8.3–17.5% to median execution time and about 2.8% to script bytes. Also removing Gather raised median time to 1.39–2.68 times Ross's. This is a result about the current compiler and stack-based fallback. It does not establish that any one opcode is indispensable.

## Experiment

| Variant | Dot and BitProduct | Indexed reads |
|---|---|---|
| Ross | Ross's native vector operations | Ross's Gather |
| Hybrid + Gather | Compiled arithmetic blocks | Ross's Gather |
| Ross − Gather | Ross's native vector operations | Ross's script expansion |
| Hybrid | Compiled arithmetic blocks | Ross's script expansion |

The comparison is within the same modified Kaspa txscript binary. The reference uses the actual operations from [Ross's branch](https://github.com/RossKU/rusty-kaspa/tree/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd) and the [three-operation harness](https://github.com/RossKU/pqhf/tree/7d7e10a3f2b23bd75e4b72ae5e067be8e4a524c6/bench). All variants retain the common host, scalar field operations, field definition, inversion and hashing. The hybrid translates arithmetic sites using a trace of the existing script, emits a deduplicated program dictionary, and executes small register DAGs over streamed rows. The only arithmetic gates are base-field add, subtract and multiply. The block ABI also provides bounded iteration, state feedback, broadcasting, and optional selector bits. It has no general jumps.

**Scope.** The experiment replaces vector operations within Ross's schedule. It does not compile a complete verifier from scratch, fuse adjacent blocks, or keep registers live across separate host invocations. A compiler starting from the verifier source could choose different memory layouts and avoid some of the Gather fallback cost. The executable subset covers the fixture tower encodings. No production maturity or consensus cost schedule is implied.

## 1. Complete Stwo scripts

All queries were checked. The 15-query circuit proof, 21-query QM31 proof with per-round work checks and 70-query recursion proof are separate fixtures. The 15-query case uses 577 Dot sites and 729 BitProduct sites. No proof payload was truncated. All four variants used identical payload bytes for each row group.

| Workload | Variant | Median ms | p10–p90 ms | Peak heap KiB | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|
| stwo-15 | Ross | 4.012 | 3.575–5.052 | 134.1 | 64,617 | 134,256 |
| stwo-15 | Hybrid + Gather | 4.713 | 4.340–6.181 | 199.4 | 66,402 | 134,256 |
| stwo-15 | Ross − Gather | 10.084 | 9.380–11.918 | 405.9 | 153,334 | 134,256 |
| stwo-15 | Hybrid | 10.746 | 10.057–12.902 | 407.7 | 155,119 | 134,256 |
| stwo-21 | Ross | 5.328 | 4.820–6.362 | 208.4 | 82,134 | 184,808 |
| stwo-21 | Hybrid + Gather | 6.140 | 5.683–7.870 | 210.6 | 84,393 | 184,808 |
| stwo-21 | Ross − Gather | 12.422 | 11.565–14.531 | 436.3 | 184,414 | 184,808 |
| stwo-21 | Hybrid | 13.403 | 12.421–15.083 | 438.5 | 186,673 | 184,808 |
| stwo-70 | Ross | 20.564 | 18.756–24.647 | 504.9 | 254,676 | 860,264 |
| stwo-70 | Hybrid + Gather | 22.274 | 20.467–25.140 | 511.9 | 261,786 | 860,264 |
| stwo-70 | Ross − Gather | 27.358 | 25.582–30.401 | 854.2 | 350,217 | 860,264 |
| stwo-70 | Hybrid | 28.672 | 26.596–32.141 | 861.2 | 357,327 | 860,264 |

The two-by-two design isolates a large cost in the fallback for indexed reads. For 15 queries, replacing Gather alone took Ross from 4.012 to 10.084 ms. Replacing only the two arithmetic operations took it to 4.713 ms. The 88,717-byte growth from removing Gather is identical under both arithmetic backends. These are end-to-end script differences, including parsing and stack traffic. They do not measure the CPU cost of a single Gather.

**Size matters independently.** The 15-query Hybrid plus Gather has 200,658 bytes of script and payload before framing. Without Gather it has 289,375. The latter already exceeds the harness's 250,000-byte transaction equivalent under the transient cap. The 21- and 70-query fixtures exceed that threshold even with Ross's original three. The 70-query redeem script alone exceeds 250,000 bytes. I ran the execution layer with an unrestricted script-unit budget, as in the measurement harness. Acceptance here establishes no mempool or block eligibility. The degree-six four-query fixture was excluded because Ross's three-operation generator requires equal FRI steps. No seven-operation result was substituted.

## 2. RISC Zero seal with a live constraint callback

The legacy 222,668-byte seal was verified with risc0-zkp 3.0.6, risc0-core 3.0.2 and kaspa-r0-recursion-legacy 0.1.0. The native control runs the original verification. The other four runs replace the constraint polynomial callback with a script over the 2×2 BabyBear representation. Each run binds the native verifier's live inputs to the auxiliary payload, runs that script, and returns its checked result to the native verifier. The remainder, including the transcript, commitment checks and FRI, stays native. The callback runs once. This is a verification benchmark of a legacy fixture, not a recommendation to use the legacy system.

Script and payload columns here are **only the added callback**. The seal and control data are common inputs already resident in memory. The native row requires no callback payload or script. The native binary and its verifier code are excluded from all script sizes. The timed region includes transaction and VM setup inside the callback.

| Workload | Variant | Median ms | p10–p90 ms | Peak heap KiB | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|
| r0-live | Ross | 24.736 | 22.493–29.632 | 1,007.7 | 65,313 | 211,856 |
| r0-live | Hybrid + Gather | 25.599 | 22.955–30.930 | 1,072.8 | 65,670 | 211,856 |
| r0-live | Ross − Gather | 34.348 | 31.267–39.080 | 1,721.2 | 286,242 | 211,856 |
| r0-live | Hybrid | 35.059 | 31.965–39.937 | 1,722.3 | 286,599 | 211,856 |
| r0-live | Native | 24.081 | 22.139–33.891 | 227.6 | 0 | 0 |

The 3.5% gap between Ross and Hybrid plus Gather is small compared with run-to-run variability. The median paired ratio is 1.018. The isolated script below shows a larger arithmetic difference, diluted in the complete run by the common native work.

## 3. RISC Zero script sections

The independent section tests use field values exported by the instrumented native verifier. Deg4 encodes a single degree-four extension. Tower reorders the same field in a 2×2 tower to enable Ross's optimized path. The polynomial row is the constraint polynomial at the challenge point. The other scripts cover evaluation of U at z, a DEEP query, three separate FRI folds and final evaluation. Each per-query script here uses the first query. No extrapolation to full script costs is made.

| Workload | Variant | Median ms | p10–p90 ms | Peak heap KiB | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|
| r0-Tower-poly | Ross | 0.736 | 0.664–0.958 | 719.4 | 65,313 | 211,856 |
| r0-Tower-poly | Hybrid + Gather | 1.176 | 1.073–1.480 | 784.1 | 65,670 | 211,856 |
| r0-Tower-poly | Ross − Gather | 11.145 | 10.371–12.645 | 1,217.2 | 286,242 | 211,856 |
| r0-Tower-poly | Hybrid | 11.496 | 10.794–12.595 | 1,217.9 | 286,599 | 211,856 |
| r0-Deg4-poly | Ross | 1.601 | 1.445–1.876 | 891.8 | 65,304 | 211,856 |
| r0-Deg4-poly | Hybrid + Gather | 1.180 | 1.048–1.375 | 784.0 | 65,661 | 211,856 |
| r0-Deg4-poly | Ross − Gather | 11.618 | 10.854–13.067 | 1,341.4 | 286,233 | 211,856 |
| r0-Deg4-poly | Hybrid | 11.134 | 10.588–12.818 | 1,217.8 | 286,590 | 211,856 |
| r0-Tower-evalu | Ross | 0.131 | 0.127–0.226 | 44.8 | 2,158 | 20,592 |
| r0-Tower-evalu | Hybrid + Gather | 0.235 | 0.227–0.350 | 38.9 | 2,351 | 20,592 |
| r0-Tower-evalu | Ross − Gather | 0.346 | 0.328–0.472 | 51.0 | 6,271 | 20,592 |
| r0-Tower-evalu | Hybrid | 0.470 | 0.427–0.592 | 48.3 | 6,464 | 20,592 |
| r0-Tower-deep | Ross | 0.024 | 0.023–0.030 | 4.6 | 939 | 5,519 |
| r0-Tower-deep | Hybrid + Gather | 0.031 | 0.031–0.053 | 6.9 | 1,307 | 5,519 |
| r0-Tower-deep | Ross − Gather | 0.091 | 0.088–0.148 | 8.1 | 2,173 | 5,519 |
| r0-Tower-deep | Hybrid | 0.097 | 0.095–0.149 | 9.3 | 2,541 | 5,519 |
| r0-Tower-fold0 | Ross | 0.014 | 0.014–0.015 | 5.1 | 1,393 | 307 |
| r0-Tower-fold0 | Hybrid + Gather | 0.019 | 0.019–0.021 | 5.8 | 1,596 | 307 |
| r0-Tower-fold0 | Ross − Gather | 0.031 | 0.031–0.034 | 5.1 | 1,704 | 307 |
| r0-Tower-fold0 | Hybrid | 0.037 | 0.036–0.056 | 5.8 | 1,907 | 307 |
| r0-Tower-fold1 | Ross | 0.018 | 0.014–0.074 | 5.1 | 1,375 | 307 |
| r0-Tower-fold1 | Hybrid + Gather | 0.025 | 0.019–0.094 | 5.8 | 1,578 | 307 |
| r0-Tower-fold1 | Ross − Gather | 0.039 | 0.032–0.080 | 5.1 | 1,686 | 307 |
| r0-Tower-fold1 | Hybrid | 0.045 | 0.037–0.103 | 5.8 | 1,889 | 307 |
| r0-Tower-fold2 | Ross | 0.017 | 0.013–0.079 | 5.1 | 1,359 | 306 |
| r0-Tower-fold2 | Hybrid + Gather | 0.023 | 0.019–0.082 | 5.8 | 1,562 | 306 |
| r0-Tower-fold2 | Ross − Gather | 0.038 | 0.030–0.127 | 5.1 | 1,670 | 306 |
| r0-Tower-fold2 | Hybrid | 0.045 | 0.036–0.138 | 5.8 | 1,873 | 306 |
| r0-Tower-final | Ross | 0.009 | 0.009–0.010 | 2.7 | 172 | 1,042 |
| r0-Tower-final | Hybrid + Gather | 0.011 | 0.011–0.012 | 3.4 | 261 | 1,042 |
| r0-Tower-final | Ross − Gather | 0.009 | 0.009–0.009 | 2.7 | 172 | 1,042 |
| r0-Tower-final | Hybrid | 0.011 | 0.011–0.012 | 3.4 | 261 | 1,042 |

Field representation changes the ranking. Hybrid plus Gather ran the direct degree-four polynomial script in 1.180 ms against Ross's 1.601 ms. In the 2×2 tower, Ross took 0.736 ms and the hybrid took 1.176 ms. The full CSV includes every section under both encodings.

## 4. Sensitivity to optimized arithmetic

This second pass sets KASPA_NO_WORD=1 in Ross's measurement patch. It disables Ross's 31-bit word kernels, including those shared by the host. The prototype still uses Rust constant-modulus specializations for M31 and BabyBear. This is an intentionally asymmetric control. The default optimized measurements above are the main comparison.

| Workload | Variant | Median ms | p10–p90 ms | Peak heap KiB | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|
| stwo-15 | Ross | 5.140 | 4.849–6.172 | 134.1 | 64,617 | 134,256 |
| stwo-15 | Hybrid + Gather | 4.378 | 4.105–4.959 | 199.4 | 66,402 | 134,256 |
| stwo-15 | Ross − Gather | 10.757 | 10.126–12.564 | 405.9 | 153,334 | 134,256 |
| stwo-15 | Hybrid | 10.162 | 9.466–12.355 | 407.7 | 155,119 | 134,256 |
| stwo-21 | Ross | 7.012 | 6.595–8.782 | 208.4 | 82,134 | 184,808 |
| stwo-21 | Hybrid + Gather | 6.140 | 5.590–7.301 | 210.6 | 84,393 | 184,808 |
| stwo-21 | Ross − Gather | 14.082 | 13.042–16.230 | 436.3 | 184,414 | 184,808 |
| stwo-21 | Hybrid | 13.383 | 11.919–15.376 | 438.5 | 186,673 | 184,808 |
| stwo-70 | Ross | 24.429 | 22.577–27.409 | 504.9 | 254,676 | 860,264 |
| stwo-70 | Hybrid + Gather | 21.904 | 20.521–25.710 | 511.9 | 261,786 | 860,264 |
| stwo-70 | Ross − Gather | 30.947 | 28.725–34.085 | 854.2 | 350,217 | 860,264 |
| stwo-70 | Hybrid | 28.120 | 26.619–31.631 | 861.2 | 357,327 | 860,264 |

## 5. Measurement and verification

- Linux x86-64 sandbox, virtual AMD EPYC 9V74, one benchmark thread pinned to logical CPU 2, Rust 1.95.0 release profile, LTO disabled, 16 codegen units, default target CPU. Wall-clock timing used Rust Instant. Other machine activity and scheduling can affect measurements.
- Five warmup rounds per case followed by 101 measured rounds for the default configuration and 51 for the sensitivity control. Variant order rotated by one slot per round. Percentiles use the nearest rank to the fractional index in the sorted samples. These are distribution summaries, not confidence intervals.
- Script timings span vm.execute(), including script decoding, P2SH evaluation and arithmetic dictionary decoding. Offline compilation, file I/O, transaction creation, VM construction and teardown are excluded for standalone scripts. Live receipt verification is scoped separately above.
- Memory comes from a separate allocator-instrumented binary, three repetitions with identical peaks per case. Peak is the largest increase in live requested Rust heap bytes during the timed operation relative to its entry. Allocation volume counts cumulative requested bytes, charging the new size on reallocation. These metrics exclude preallocated input storage, stack, allocator metadata, untracked native allocations and program image. They do not measure process RSS. A vector capacity boundary can change peak heap discontinuously.
- Script size is the actual serialized redeem bytecode, including the hybrid program definitions and call indices. It excludes transaction framing and the proof payload. Sizes are bytes and KiB denotes 1,024 bytes.
- The compiler compared each replacement's bytes with the original opcode output before benchmarking. All valid cases passed. The suite rejected 512 scripted payload mutations across four variants and 17 workloads per pass, plus five wrong-claim checks for the live receipt. It also exercised malformed block descriptors, noncanonical residues, shape constraints and partial vector tails. These are functional checks on the fixtures, not a soundness audit.

## 6. Decision

Retain Ross's optimized branch as the reference. Keep efficient indexed access as a separate design decision from field arithmetic. The next useful experiment is to fuse consecutive arithmetic and data movement into a larger region with resident buffers, then test the same fixtures and a held-out proof system. The current prototype pays the old host boundary on every translated call, so it cannot establish the cost of that alternative.
