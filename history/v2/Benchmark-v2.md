# Verifier opcodes · second Rust experiment

22 December 2026 · All baselines rerun on the same CPU and proof bytes

**The most useful change is keeping dependent work together.** V2 lowered median wall time by 12.8–22.0% versus Ross’s optimized three-opcode scripts on the three complete Stwo proofs. All three scripts got smaller. Peak live heap grew on the smaller two proofs. The full RISC Zero run changed by about 1%, with substantially overlapping timing distributions.

**The control changes the interpretation.** I also ran Ross’s arithmetic inside the exact same fused regions, with the same handling of reads and the same dictionary overhead. This was faster than V2 on every Stwo proof. A programmable interpreter buys flexibility at a measurable execution cost here. The primary comparison combines fewer host calls, different memory traffic, compact indices and a change in metering overhead. It cannot attribute the gain to faster field arithmetic.

## Changes relative to the first implementation

| Change | What executes |
|---|---|
| Persistent registers | Buffer ids stay live across arithmetic calls inside a region. The arithmetic scratch bank lasts for the script. Only the changed stack suffix is exported at a barrier. |
| Fusion | The compiler turns straight-line arithmetic, constant-index stack moves, slices, concatenations and reads into one DAG per region. Single-use products can fuse into add or subtract gates. |
| Allocation and reuse | A last-use pass allocates physical word registers after fusion. Buffer operands carry expiration bits so memory can be freed or appended to in place. |
| Indexed reads | Checked gathers read directly from register, host or payload storage. A literal table uses byte indices where possible, with the maximum value reserved for zero padding. Larger indices use u16. |
| Modular arithmetic | M31 uses the Mersenne fold. BabyBear uses reciprocal reduction. Masked columns are validated before skipping inactive updates. |

| Fixture | Arithmetic calls | Regions including reads | Multi-call regions | Calls dependent on prior arithmetic | Direct links¹ | Indexed reads | Max calls in one region |
|---|---:|---:|---:|---:|---:|---:|---:|
| stwo-15 | 1,306 | 157 | 99 | 792 | 192 | 179 | 24 |
| stwo-21 | 1,780 | 211 | 135 | 1,080 | 264 | 227 | 24 |
| stwo-70 | 6,631 | 653 | 429 | 3,432 | 1,552 | 196 | 25 |
| r0-live | 10 | 9 | 2 | 2 | 0 | 23 | 2 |

¹ Count of calls with at least one operand directly produced by an earlier arithmetic call. The wider dependency count includes paths through slices, concatenations and indexed reads. The largest Stwo plan needed 21 physical word slots per lane, down from a maximum of 56 virtual slots before allocation. Each Stwo dictionary fused 39 product gates, counted once per program definition. The compiler does not eliminate host barriers around scalar field operations, hashing and control flow.

## Complete Stwo proofs

Ross uses the supplied optimized Dot, BitProduct and Gather opcodes. V1 + Gather uses programmable arithmetic with Ross’s Gather. V1 expanded uses the same programmable arithmetic with Ross’s script expansion of indexed reads. Ross expanded retains his arithmetic and expands indexed reads. V2 runs all the changes above. Ross in regions is an extra control I built and is separate from Ross’s published baseline.

| Fixture | Variant | Median ms | p10–p90 ms | Peak heap B | Allocated B | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|---:|
| stwo-15 | Ross | 3.417 | 3.272–4.141 | 137,336 | 4,936,335 | 64,617 | 134,256 |
| stwo-15 | V1 + Gather | 4.140 | 3.959–4.872 | 204,163 | 4,963,658 | 66,402 | 134,256 |
| stwo-15 | V1 expanded | 9.837 | 9.249–11.892 | 417,471 | 18,005,568 | 155,119 | 134,256 |
| stwo-15 | V2 | 2.982 | 2.828–3.841 | 149,969 | 2,508,346 | 62,938 | 134,256 |
| stwo-15 | Ross in regions | 2.536 | 2.389–3.413 | 151,553 | 3,284,742 | 62,938 | 134,256 |
| stwo-15 | Ross expanded | 9.012 | 8.594–11.328 | 415,686 | 18,043,783 | 153,334 | 134,256 |
| stwo-21 | Ross | 5.513 | 4.810–7.131 | 213,414 | 6,224,957 | 82,134 | 184,808 |
| stwo-21 | V1 + Gather | 6.643 | 5.969–8.301 | 215,673 | 6,202,610 | 84,393 | 184,808 |
| stwo-21 | V1 expanded | 14.365 | 12.714–18.051 | 449,025 | 20,703,904 | 186,673 | 184,808 |
| stwo-21 | V2 | 4.602 | 4.141–6.815 | 215,505 | 3,230,706 | 79,620 | 184,808 |
| stwo-21 | Ross in regions | 3.918 | 3.512–5.346 | 217,089 | 4,243,174 | 79,620 | 184,808 |
| stwo-21 | Ross expanded | 13.138 | 11.588–16.314 | 446,766 | 20,726,251 | 184,414 | 184,808 |
| stwo-70 | Ross | 20.076 | 17.951–23.088 | 517,028 | 16,742,485 | 254,676 | 860,264 |
| stwo-70 | V1 + Gather | 22.062 | 19.653–25.189 | 524,138 | 17,084,628 | 261,786 | 860,264 |
| stwo-70 | V1 expanded | 28.924 | 26.073–32.540 | 881,823 | 31,097,576 | 357,327 | 860,264 |
| stwo-70 | V2 | 15.668 | 14.184–18.316 | 510,497 | 10,676,493 | 248,145 | 860,264 |
| stwo-70 | Ross in regions | 14.824 | 13.435–18.313 | 510,497 | 12,495,765 | 248,145 | 860,264 |
| stwo-70 | Ross expanded | 26.917 | 24.142–30.344 | 874,713 | 30,761,577 | 350,217 | 860,264 |

## Relative changes

Each percentage compares the named quantity for V2 with the rerun baseline. Negative is lower. Faster rounds counts paired observations with lower V2 execution time. The ratios of medians and the paired distributions are available separately in the archive.

| Fixture | Comparison | Time | Peak heap | Allocated | Script | Faster rounds |
|---|---|---:|---:|---:|---:|---:|
| stwo-15 | V2 vs Ross | -12.8% | +9.2% | -49.2% | -2.6% | 92/101 |
| stwo-15 | V2 vs V1 + Gather | -28.0% | -26.5% | -49.5% | -5.2% | 94/101 |
| stwo-15 | V2 vs V1 expanded | -69.7% | -64.1% | -86.1% | -59.4% | 101/101 |
| stwo-15 | V2 vs Ross in regions | +17.6% | -1.0% | -23.6% | +0.0% | 8/101 |
| stwo-21 | V2 vs Ross | -16.5% | +1.0% | -48.1% | -3.1% | 81/101 |
| stwo-21 | V2 vs V1 + Gather | -30.7% | -0.1% | -47.9% | -5.7% | 91/101 |
| stwo-21 | V2 vs V1 expanded | -68.0% | -52.0% | -84.4% | -57.3% | 100/101 |
| stwo-21 | V2 vs Ross in regions | +17.5% | -0.7% | -23.9% | +0.0% | 16/101 |
| stwo-70 | V2 vs Ross | -22.0% | -1.3% | -36.2% | -2.6% | 97/101 |
| stwo-70 | V2 vs V1 + Gather | -29.0% | -2.6% | -37.5% | -5.2% | 97/101 |
| stwo-70 | V2 vs V1 expanded | -45.8% | -42.1% | -65.7% | -30.6% | 97/101 |
| stwo-70 | V2 vs Ross in regions | +5.7% | +0.0% | -14.6% | +0.0% | 22/101 |
| r0-live | V2 vs Ross | +1.0% | -12.6% | -58.4% | +0.3% | 39/101 |
| r0-live | V2 vs V1 + Gather | -1.2% | -17.9% | -52.6% | -0.2% | 59/101 |
| r0-live | V2 vs V1 expanded | -31.3% | -48.8% | -88.5% | -77.1% | 99/101 |
| r0-live | V2 vs Ross in regions | +2.2% | -14.4% | -24.8% | +0.0% | 34/101 |

## RISC Zero receipt

The entire 222,668-byte legacy seal is verified. The script replaces only the constraint polynomial in a native verifier. The adapter binds live evaluations, globals and the mixing challenge, executes the script and returns its checked total. Transcript, commitment checks and FRI remain native. This uses risc0-zkp 3.0.6, risc0-core 3.0.2 and kaspa-r0-recursion-legacy 0.1.0. The script and payload columns cover the added callback only. The common seal and control data are already resident. Native has no callback. Timing includes VM setup inside the callback.

| Fixture | Variant | Median ms | p10–p90 ms | Peak heap B | Allocated B | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|---:|
| r0-live | Ross | 23.251 | 22.227–26.900 | 1,031,881 | 5,945,677 | 65,313 | 211,856 |
| r0-live | V1 + Gather | 23.758 | 22.446–27.496 | 1,098,527 | 5,211,543 | 65,670 | 211,856 |
| r0-live | V1 expanded | 34.165 | 31.764–42.406 | 1,763,660 | 21,429,736 | 286,599 | 211,856 |
| r0-live | V2 | 23.485 | 22.285–29.205 | 902,221 | 2,470,793 | 65,541 | 211,856 |
| r0-live | Ross in regions | 22.974 | 21.993–28.521 | 1,054,044 | 3,285,633 | 65,541 | 211,856 |
| r0-live | Ross expanded | 33.557 | 31.812–41.720 | 1,762,552 | 22,229,410 | 286,242 | 211,856 |
| r0-live | Native | 22.596 | 21.467–26.411 | 233,105 | 741,693 | 0 | 0 |

### Isolated polynomial and other sections

Changing the extension representation reverses the result for the constraint polynomial. V2 took about 42% longer than Ross on the 2×2 tower used in the live verifier and about 33% less time on the degree-four representation. Only the tower was used in the full receipt. The section runs replay actual exported verification data and overlap the live workload. They cannot be summed into a receipt time.

| Fixture | Variant | Median ms | p10–p90 ms | Peak heap B | Allocated B | Script B | Payload B |
|---|---|---:|---:|---:|---:|---:|---:|
| r0-Tower-poly | Ross | 0.672 | 0.628–0.817 | 736,676 | 5,141,852 | 65,313 | 211,856 |
| r0-Tower-poly | V1 + Gather | 1.064 | 1.015–1.216 | 802,963 | 4,407,359 | 65,670 | 211,856 |
| r0-Tower-poly | V1 expanded | 10.746 | 10.306–11.574 | 1,247,167 | 20,404,623 | 286,599 | 211,856 |
| r0-Tower-poly | V2 | 0.953 | 0.914–1.086 | 606,786 | 1,666,738 | 65,541 | 211,856 |
| r0-Tower-poly | Ross in regions | 0.640 | 0.600–0.803 | 758,609 | 2,481,578 | 65,541 | 211,856 |
| r0-Deg4-poly | Ross | 1.416 | 1.347–1.621 | 913,152 | 5,570,274 | 65,304 | 211,856 |
| r0-Deg4-poly | V1 + Gather | 1.047 | 1.025–1.233 | 802,819 | 4,407,141 | 65,661 | 211,856 |
| r0-Deg4-poly | V1 expanded | 10.584 | 10.296–11.737 | 1,247,023 | 20,404,405 | 286,590 | 211,856 |
| r0-Deg4-poly | V2 | 0.945 | 0.915–1.179 | 541,106 | 1,600,982 | 65,532 | 211,856 |
| r0-Deg4-poly | Ross in regions | 1.437 | 1.384–1.685 | 931,138 | 2,844,462 | 65,532 | 211,856 |

| RISC Zero section | Ross µs | V1 + Gather µs | V1 expanded µs | V2 µs | Ross in regions µs |
|---|---:|---:|---:|---:|---:|
| r0-Deg4-deep | 28.71 | 32.18 | 98.28 | 20.34 | 19.65 |
| r0-Deg4-evalu | 429.06 | 233.31 | 450.32 | 219.14 | 419.39 |
| r0-Deg4-final | 10.23 | 11.82 | 11.64 | 8.10 | 7.66 |
| r0-Deg4-fold0 | 17.83 | 19.45 | 37.52 | 15.79 | 15.70 |
| r0-Deg4-fold1 | 17.88 | 19.46 | 37.92 | 15.71 | 15.64 |
| r0-Deg4-fold2 | 17.86 | 19.34 | 37.45 | 15.62 | 15.52 |
| r0-Deg4-poly | 1,416.32 | 1,047.32 | 10,584.09 | 945.07 | 1,437.45 |
| r0-Tower-deep | 22.59 | 31.67 | 96.78 | 21.00 | 14.01 |
| r0-Tower-evalu | 130.10 | 237.38 | 479.85 | 222.75 | 112.09 |
| r0-Tower-final | 8.85 | 11.62 | 11.52 | 7.82 | 6.30 |
| r0-Tower-fold0 | 13.34 | 19.02 | 37.12 | 15.55 | 11.63 |
| r0-Tower-fold1 | 13.34 | 18.99 | 36.98 | 15.33 | 11.44 |
| r0-Tower-fold2 | 13.15 | 18.80 | 37.11 | 15.49 | 11.36 |
| r0-Tower-poly | 672.32 | 1,064.08 | 10,746.15 | 953.47 | 640.05 |

## Reproduction and limits

- The original [RossKU/rusty-kaspa snapshot](https://github.com/RossKU/rusty-kaspa/tree/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd) and [benchmark harness](https://github.com/RossKU/pqhf/tree/7d7e10a3f2b23bd75e4b72ae5e067be8e4a524c6/bench) are pinned in the archive. The original fixtures and manifests are retained. See README.md for build instructions. The reference directory contains the raw samples. All 146 previously measured profile and workload combinations reproduced the original script sizes, payload lengths, arithmetic counts, rejection counts and peak heap bytes.
- Linux x86-64, virtual AMD EPYC 9V74, Rust 1.95.0 release, LTO disabled, 16 codegen units. One test thread pinned to logical CPU 2. The default has the optimized word path enabled. A separate 51-round sensitivity run disables Ross’s word path. This switch leaves V2’s kernels enabled. Use the default for the comparison.
- Five warmups and 101 measured rounds per default case, rotating the order each round. Wall time uses Rust Instant. Standalone timings include P2SH execution, decoding, dictionary construction and arithmetic. File I/O, translation, transaction and VM construction and teardown are outside the standalone timer. The p10–p90 ranges describe the samples. They are sensitive to shared-machine load.
- Peak heap measures maximum live requested Rust heap bytes above entry in a separate instrumented binary. The three repetitions agreed per case. Allocated bytes are cumulative requests, counting the new size on reallocation. The counters exclude stack, allocator overhead, program image and pre-existing input buffers. They do not measure process RSS. Script bytes include the dictionary and region instructions and exclude the payload and transaction framing.
- Every translated arithmetic site was compared with Ross through V1. V2 and the matched control were checked against both V1 stacks after each region. Each pass rejected 768 scripted mutations across six variants and 17 script workloads, plus seven wrong-claim cases for the receipt including native. The suite also covers malformed descriptors, masked noncanonical inputs, tails, expired registers and index bounds. These are fixture and implementation checks only.
- The experimental opcodes have local shape and size bounds but no consensus gas schedule. The ordinary Ross opcodes still perform upstream unit accounting. All tests use an unrestricted script-unit budget. V2 script plus payload totals 197,194, 264,428 and 1,108,409 bytes before framing on Stwo-15, -21 and -70. The last two exceed the prior harness’s 250,000-byte transaction equivalent. The four-query degree-six case remains outside the original three-opcode generator. These results establish no network eligibility or performance on unseen proof systems.

## Decision

Keep the bounded register interface and indexed reads as the common experiment. For the next comparison, test a compiler that recognizes common arithmetic DAGs and dispatches to equivalent optimized kernels while retaining the generic fallback. Measure with identical validation and pricing before deciding which operations should enter consensus. The current results support a shared execution model, while leaving the minimum instruction set open.
