# Kaspa verifier experiment 3

22 December 2026 · Rust · 101 repetitions per case · 215 cases

**Try transparent execution first.** On three complete Stwo proofs, the node saved 25.8–29.3% of the original execution time while reading Ross’s exact bytes. The programmable hybrid saved another 9.9–11.8% relative to the fused node. This is the incremental performance case for new instructions. The stronger reason to explore them is portability to future verifiers.

**The choice depends on the workload.** The live RISC Zero receipt was effectively tied. The hybrid halved the time for one SP1 Merkle opening, yet lost to the fused original on the fastest WHIR encoding. Binary fields benefited most from a packed arithmetic implementation. A generic prime-field interpreter alone cannot deliver those gains.

## 1. Same proofs, fresh baselines

| Workload | Path | Median ms | p10–p90 | Peak heap B | Allocation volume B | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|---:|
| stwo-15 | Ross | 3.578 | 3.354–4.327 | 137,336 | 4,936,335 | 64,617 | 134,256 |
| stwo-15 | Same script, fused | 2.656 | 2.495–3.209 | 137,312 | 4,167,749 | 64,617 | 134,256 |
| stwo-15 | V2 | 3.016 | 2.850–3.521 | 149,993 | 2,508,370 | 62,938 | 134,256 |
| stwo-15 | V3 | 2.343 | 2.175–2.789 | 155,993 | 3,040,358 | 62,938 | 134,256 |
| stwo-15 | Source → V3 | 2.292 | 2.173–2.897 | 155,993 | 3,040,358 | 62,938 | 134,256 |
| stwo-21 | Ross | 4.949 | 4.573–5.665 | 213,414 | 6,224,957 | 82,134 | 184,808 |
| stwo-21 | Same script, fused | 3.659 | 3.424–4.118 | 213,414 | 5,192,273 | 82,134 | 184,808 |
| stwo-21 | V2 | 4.131 | 3.897–4.642 | 215,529 | 3,230,730 | 79,620 | 184,808 |
| stwo-21 | V3 | 3.234 | 2.953–3.751 | 221,529 | 3,912,080 | 79,620 | 184,808 |
| stwo-21 | Source → V3 | 3.187 | 2.945–3.724 | 221,529 | 3,912,080 | 79,620 | 184,808 |
| stwo-70 | Ross | 19.960 | 18.137–24.156 | 517,028 | 16,742,485 | 254,676 | 860,264 |
| stwo-70 | Same script, fused | 14.115 | 12.851–17.406 | 517,028 | 12,313,351 | 254,676 | 860,264 |
| stwo-70 | V2 | 15.514 | 14.544–19.329 | 510,497 | 10,676,517 | 248,145 | 860,264 |
| stwo-70 | V3 | 12.717 | 11.612–16.070 | 510,497 | 10,831,817 | 248,145 | 860,264 |
| stwo-70 | Source → V3 | 12.602 | 11.630–15.030 | 510,490 | 10,831,805 | 248,138 | 860,264 |

| Workload | V3 vs Ross | V3 vs V2 | V3 vs fused original | Rounds beating fused original | V3 heap vs Ross |
|---|---:|---:|---:|---:|---:|
| stwo-15 | -34.5% | -22.3% | -11.8% | 90/101 | +13.6% |
| stwo-21 | -34.7% | -21.7% | -11.6% | 91/101 | +3.8% |
| stwo-70 | -36.3% | -18.0% | -9.9% | 83/101 | -1.3% |

Percentages compare medians. Lower is better. The full CSV includes exact bytes. The paired file includes the distribution of within-round ratios. Only the serialized script contributes to the script column. The input proof payload is separate.

## 2. Five experiments

**Automatic recognition.** At dictionary installation the engine compares complete arithmetic descriptors with compiler-generated templates, including wiring, constants, flags and outputs. Exact matches use the corresponding optimized field operation. Other programs run through the original interpreter. The contract test changes a single multiply to an addition, checks fallback and verifies the result and budget. This recognizes canonical programs, so algebraically equivalent rewrites can miss. The frontend targets these templates. A 100% match on the generated corpus does not estimate arbitrary third-party code coverage.

**Transparent fusion.** The VM scans the original bytes at execution time. It combines literal arguments with operations such as Pick, Roll, slice, payload read, Gather, Dot and BitProduct. Unmatched instructions use upstream decoding. The original P2SH commitment, operands, serialized bytes and measured upstream script units were unchanged on the tested scripts. It performed 5,500, 7,331 and 33,146 fused groups on the three Stwo proofs. This experiment fuses instruction sequences around individual operations. The hybrid additionally shares buffers across vector calls.

**Metering.** Before vector work, both implementations debit a common experimental counter. A vector with input byte lengths A and B, n columns and m rows costs 32 + A + B + n × m × w², where w is the wider logical input element in four-byte words, accounting for row broadcast and initial state. An indexed read of c elements of width b costs 32 + c × (b + 2). The scripts passed at the measured budget and failed one tick below it. Hybrid plans separately bound dictionary and region bytes plus n × m × virtual slots. The ordinary host continues to enforce its own script units.

The common vector counter deliberately excludes hashing, scalar work and other host costs. It gave each equivalent vector schedule the same price. It does not capture the large cost disparity between generic and packed binary arithmetic. Upstream script units on hybrid programs omit a production price for the new instructions. Do not interpret the lower upstream total as a gas saving. Production adoption still requires full accounting and validation of all paths, including inactive branches, malformed scripts and maximum stack use.

**Source compilation.** A new backend captures typed vector sites from the original Stwo generator, interleaved with opaque host fragments. It compiles without reading proof operands to infer vector widths. Reference execution is used separately for validation. The backend keeps the original verifier schedule and merges adjacent payload spans. It produced identical bytes to V3 on 15 and 21 queries and saved just seven bytes on 70. Timing differences between identical programs reflect measurement variation. This experiment leaves an independent whole-verifier rewrite open.

**New systems.** The extra cases cover two full Open Magnetar proofs, a full Plonky3 WHIR opening proof, and SP1 and leanVM sections. Scope is specified below. OpenVM, Binius and Flock have no standalone results in this package. The binary examples are separate implementations and should not be extrapolated to those systems.

## 3. Isolate the execution effects

Median microseconds. V2 is the prior generic region evaluator rebuilt with the shared laboratory meter and validation hooks. V2 + fusion combines it with host superinstructions. Auto only enables pattern recognition without host fusion. V3 enables both. Forced kernels reproduces the earlier control with unconditional Ross kernels inside the same regions and no transparent host fusion.

| Workload | Ross | Same script, fused | V2 | V2 + fusion | Auto only | V3 | Forced kernels |
|---|---:|---:|---:|---:|---:|---:|---:|
| stwo-15 | 3,577.65 | 2,656.28 | 3,016.38 | 2,689.78 | 2,656.80 | 2,343.40 | 2,597.92 |
| stwo-21 | 4,948.82 | 3,658.98 | 4,131.27 | 3,658.27 | 3,604.86 | 3,233.61 | 3,587.51 |
| stwo-70 | 19,959.74 | 14,114.57 | 15,513.98 | 13,536.39 | 14,725.62 | 12,717.41 | 14,779.50 |
| r0-live | 25,959.16 | 25,993.60 | 26,305.49 | 26,198.52 | 26,172.81 | 25,981.59 | 25,911.90 |
| r0-Tower-poly | 751.31 | 921.93 | 1,040.06 | 971.86 | 717.68 | 662.60 | 675.67 |
| r0-Deg4-poly | 1,577.51 | 1,681.51 | 999.64 | 912.64 | 1,134.91 | 1,119.82 | 1,492.91 |

On Stwo, automatic recognition alone landed within 2.3% of the forced control. The additional V3 gain comes from also fusing host instructions. The comparison would be misleading if all gains were attributed to recognizing arithmetic.

## 4. RISC Zero

| Workload | Path | Median ms | p10–p90 | Peak heap B | Allocation volume B | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|---:|
| r0-live | Native | 25.326 | 22.638–31.228 | 233,105 | 741,693 | 0 | 0 |
| r0-live | Ross | 25.959 | 23.100–31.861 | 1,031,881 | 5,945,677 | 65,313 | 211,856 |
| r0-live | Same script, fused | 25.994 | 22.974–31.593 | 1,031,761 | 5,937,807 | 65,313 | 211,856 |
| r0-live | V2 | 26.305 | 23.627–32.076 | 902,245 | 2,470,817 | 65,541 | 211,856 |
| r0-live | V3 | 25.982 | 22.939–31.100 | 1,056,276 | 3,291,391 | 65,541 | 211,856 |

The complete legacy 222,668-byte seal ran through risc0-zkp 3.0.6. Only the live constraint polynomial callback ran in Script. Its inputs are bound to actual verifier values. The other phases stayed native. Script and payload sizes cover the callback. Timing includes setup inside it. The receipt result moved by just 0.09% between V3 and Ross. The standalone RISC Zero parts in the CSV overlap that workload.

## 5. Open Magnetar

I used the independent [Open Magnetar](https://github.com/Lulzx/open-magnetar) implementation. These are local measurements of that Rust code. They cannot be attributed to Microsoft’s implementation. I compiled two RV64I ELF guests, generated proofs using the upstream profile named `provable-120`, and verified both. The profile name is an upstream parameter choice, with no independent security assessment here.

| Full check | Path | Median ms | p10–p90 ms | Peak heap B | Proof B | Callback code B |
|---|---|---:|---:|---:|---:|---:|
| fib | Native | 41.039 | 38.847–48.517 | 19,311,146 | 83,846 | 0 |
| fib | Binary DAG | 38.306 | 36.687–46.206 | 19,313,168 | 83,846 | 1340 |
| fib | Recognized DAG | 38.356 | 36.780–44.561 | 19,313,168 | 83,846 | 1340 |
| keccak-f1600 | Native | 71.970 | 67.502–86.290 | 19,722,160 | 289,982 | 0 |
| keccak-f1600 | Binary DAG | 68.799 | 63.386–84.305 | 19,724,182 | 289,982 | 1340 |
| keccak-f1600 | Recognized DAG | 68.971 | 63.677–84.059 | 19,724,182 | 289,982 | 1340 |

Fibonacci ran for 256 cycles and Keccak-f1600 for 32,768. The timed SDK call decodes the key, instance and proof. A separate GF(2¹²⁸) adapter replaces only interpolation during live verification. The compiler emits a 1,340-byte dictionary containing weights and gate programs for sizes 3 through 7. Both implementations reuse precomputed inverse denominators. Automatic recognition additionally uses prefix and suffix products. All 255 and 389 interpolations were compared against upstream in an untimed pass. Recognition showed no clear further win over the generic binary DAG. The dictionary is trusted compiler output and is not a Kaspa script.

### Same interpolation values in Kaspa

| Workload | Path | Median ms | p10–p90 | Peak heap B | Allocation volume B | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|---:|
| om-fib | Ross | 316.546 | 279.902–370.583 | 204,014 | 21,116,011 | 72,734 | 25,008 |
| om-fib | Same script, fused | 319.156 | 278.481–378.368 | 204,014 | 20,822,083 | 72,734 | 25,008 |
| om-fib | Fused + binary kernel | 1.845 | 1.676–2.806 | 204,014 | 690,796 | 72,734 | 25,008 |
| om-keccak-f1600 | Ross | 516.039 | 444.527–601.008 | 244,354 | 32,753,949 | 113,074 | 38,544 |
| om-keccak-f1600 | Same script, fused | 516.476 | 441.965–605.288 | 244,354 | 32,304,831 | 113,074 | 38,544 |
| om-keccak-f1600 | Fused + binary kernel | 3.285 | 2.633–5.165 | 244,354 | 999,512 | 113,074 | 38,544 |
| lean-eq | Ross | 4.289 | 3.914–5.341 | 52,704 | 105,904 | 734 | 1,248 |
| lean-eq | Same script, fused | 4.424 | 3.986–5.317 | 52,584 | 104,930 | 734 | 1,248 |
| lean-eq | Fused + binary kernel | 0.036 | 0.024–0.063 | 6,936 | 15,685 | 734 | 1,248 |
| lean-tensor | Ross | 12.393 | 11.050–16.257 | 635,952 | 2,236,141 | 5,384 | 144 |
| lean-tensor | Same script, fused | 12.145 | 11.023–14.512 | 635,928 | 2,200,865 | 5,384 | 144 |
| lean-tensor | Fused + binary kernel | 0.543 | 0.468–0.770 | 23,080 | 235,780 | 5,384 | 144 |
| lean-row | Ross | 2.985 | 2.656–3.681 | 144,272 | 278,975 | 83 | 2,048 |
| lean-row | Same script, fused | 3.003 | 2.612–3.652 | 144,248 | 278,489 | 83 | 2,048 |
| lean-row | Fused + binary kernel | 0.043 | 0.040–0.088 | 3,768 | 6,980 | 83 | 2,048 |

These are separate P2SH replays. Each Magnetar script checks every captured interpolation output using Gather, BitProduct, Dot and byte operations. Each leanVM script checks one exported calculation over GF(2⁶⁴) or its cubic extension. No complete leanVM proof was executed. The binary specialization detects exact field descriptors and uses fixed-width polynomial arithmetic for supported vector shapes, falling back otherwise. All three paths consume the same scripts. Ross’s branch has a prime-field word fast path and uses generic coefficient arithmetic here. The speedups are relative to that implementation. V2 does not support these binary programs. The full-proof timings above cannot be compared directly with isolated replays.

## 6. SP1 and WHIR

| Workload | Ross | Same script, fused | V2 | V2 + fusion | Auto only | V3 | Forced kernels |
|---|---:|---:|---:|---:|---:|---:|---:|
| sp1-Deg4-batch | 4.08 | 3.37 | 4.20 | 4.26 | 3.38 | 3.44 | 3.80 |
| sp1-Deg4-fold | 34.95 | 33.60 | 30.92 | 32.23 | 34.43 | 35.40 | 31.45 |
| sp1-Deg4-sumcheck | 19.59 | 17.63 | 16.43 | 15.99 | 19.19 | 18.73 | 17.56 |
| sp1-Tower-batch | 2.78 | 2.16 | 4.23 | 4.29 | 3.33 | 3.40 | 2.51 |
| sp1-Tower-fold | 30.30 | 29.20 | 30.60 | 32.11 | 31.68 | 33.16 | 27.08 |
| sp1-Tower-sumcheck | 12.66 | 10.75 | 16.43 | 16.09 | 13.48 | 13.05 | 10.72 |
| sp1-merkle | 2,117.75 | 1,777.53 | 1,874.13 | 1,874.55 | 976.34 | 974.71 | 1,484.27 |
| whir-Deg4 | 60.62 | 57.52 | 64.64 | 64.27 | 45.97 | 45.71 | 60.18 |
| whir-Tower | 24.52 | 22.01 | 63.68 | 63.67 | 26.29 | 25.93 | 23.16 |

Median microseconds. SP1 scripts use the pinned Hypercube compressed-proof dump, including one Poseidon2 Merkle opening, a query fold, batched openings and the jagged sumcheck. The Merkle case fell from 2.118 ms to 0.975 ms but grew from 29,057 to 33,342 script bytes. The smaller sections have mixed results. There is no full SP1 receipt result.

The [Plonky3 WHIR](https://docs.rs/p3-whir/0.7.0/p3_whir/) example generated a deterministic 38,615-byte opening proof with 16 variables, folding factor four and a PoW setting of eight. Native verification took 2.242 ms and 62,872 peak heap bytes. Changing an out-of-domain answer failed verification. The separate script replays all 122 authenticated rows in three batches using the weights captured from the native verifier. Each row has 16 entries. The replay excludes transcript, authentication and weight generation. On the tower encoding, transparent fusion was the fastest of the three primary candidates. The original script was just 109 bytes against 289 bytes for V3.

## 7. Measurement details

- Linux x86-64 virtual AMD EPYC 9V74, Rust 1.95.0, release, 16 codegen units, no LTO. Timed runs used CPU 2 for the main suite and CPU 6 for the separate WHIR supplement. Some build and supplement work overlapped on other cores. Wall-clock distributions reflect shared-machine noise. This is one host and one run per fixture, with repeated observations of the same proof.
- Five warmups then 101 measured rounds. Competing paths rotate order by one slot per round. The clock spans VM execution, parsing, P2SH checks and runtime matching. Standalone script timing excludes file I/O, offline lowering, transaction setup and VM construction. The native WHIR timer includes challenger initialization and verification of a decoded proof, excluding proof generation and serialization. Native Open Magnetar timing includes adapter setup and teardown.
- Peak memory is the largest incremental live Rust allocation size over three separate allocator-instrumented passes. Cumulative bytes charge the new size on reallocation. Preallocated inputs, stack, allocator overhead and program image are excluded. No process RSS claims are made.
- The 215 rows include 1,242 rejection checks per pass counted across modes, including repeated mutations of the same fixture. These are functional checks, not a soundness audit. The 200 standalone script-mode cases have separate meter records. The experiment compares optimized execution under a permissive host-unit ceiling. V3 script plus payload remains 197,194, 264,428 and 1,108,409 bytes before framing. The two larger Stwo proofs exceed the earlier harness’s 250,000-byte transaction equivalent.
- Pinned source, raw data, exact scripts, manifests, compiler code and reproducibility instructions are in Verifier-lab-v3.zip. Verifier-results-v3.csv contains all measurements. Empty fields mean the quantity is inapplicable or unmeasured. Native callbacks have no full Script size.

## Recommendation

First validate transparent fusion against the upstream interpreter on a larger corpus, including exact failure and resource accounting. It preserves the wire format. Next test packed binary kernels independently. Keep the circuit design experimental until it demonstrates an advantage on independently authored programs after full pricing. A consensus extension adds bytecode validation, register lifetime rules, deterministic charging and compiler support. The Stwo figures measure the incremental benefit that needs to justify this cost.
