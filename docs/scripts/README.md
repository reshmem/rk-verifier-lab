# Two implementations of the same verifier

**Read the two Stwo scripts at the same point in the proof.** In the first query, each verifier multiplies 152 proof values by 152 weights and sums the products. The hardcoded version invokes `OpFieldDot`. The hybrid version sends a program describing the arithmetic.

| What you can run | Hardcoded instructions | Hybrid instructions | Shared input |
|---|---|---|---|
| Stwo 15, full verifier | [64,617-byte script](stwo-15-hardcoded.asm#L4222-L4225) | [62,938-byte script](stwo-15-hybrid.asm#L3300-L3301) | [134,256-byte payload](../../current/lab/fixtures/stwo-15-0.dat) |
| SP1, batching section only | [58-byte script](sp1-Tower-batch-hardcoded.asm) | [99-byte script](sp1-Tower-batch-hybrid.asm) | [1,736-byte payload](../../current/lab/fixtures/sp1-Tower-batch-0.dat) |

The linked listings contain **every instruction and every pushed byte**. Each line starts with a decimal offset in the redeem script. The examples below spell out small integer operands in decimal. `OpTrue` pushes 1. `OpFalse` pushes an empty byte string, which also represents numeric zero. Payload ranges exclude the end offset.

[Step through the captured inputs](compare.html) by downloading the HTML file and opening it locally. [Run the Rust tests](#run-the-verifiers) for the actual transactions. Each encoding has its own funding output because the script hash changes.

## Stwo query 1

The first query opens four leaves. Here we follow the interaction leaf, the third of the four. The scripts have already derived weights from the proof transcript. The relevant weights sit 39 places below the top of the stack. Each weight has four coordinates of four bytes each. The 152 proof values are four bytes each. The result has four coordinates too.

### Read the two scripts

```text
Hardcoded · byte 28134                 Hybrid · byte 28524
39 OpPick                               OpData15 0x00010190d402e00491a70098010101
43536 44144 OpTxPayloadSubstr           OpRegion
152 1 OpFieldDot
OpFieldAdd                              OpFieldAdd
```

Both fragments take 17 bytes before `OpFieldAdd`. The hybrid has already paid for the program definitions at the [start of the script](stwo-15-hybrid.asm#L3-L4). The eight definitions occupy 427 bytes, plus three bytes for the push prefix and one for `OpDefinePlans`.

| Step | Hardcoded script | Inside the hybrid region |
|---|---|---|
| Read the values | `43536 44144 OpTxPayloadSubstr` | `01 90 d4 02 e0 04` reads 608 bytes at 43,536 into buffer 0 |
| Select weights | `39 OpPick` copies the weights | `a7` refers directly to stack depth 39 |
| Compute the sum | `152 1 OpFieldDot` | `91 a7 00 98 01 01` calls block 1 on those weights and buffer 0 for 152 columns and one row |
| Leave one result | The host pushes the sum | The header `00 01` keeps the stack and appends one item. The final `01` selects buffer 1. |
| Continue | `OpFieldAdd` | `OpFieldAdd` |

The table pairs actions by purpose. The hardcoded script picks the weights first. The region reads the payload first. In `91` the low six bits select the call to block 1. The high bit releases buffer 0 after the call. [The decoder](../../current/lab/src/verifier/adapters/reference.rs#L289-L365) defines the order.

### Find the calculation in the Rust code

The lab uses [Ross’s fork with two measurement patches](../../current/run.sh#L10-L16). The dot product below appears in the original generator. The later FRI and per-query Merkle examples use the patched generator.

**Hardcoded.** The [Stwo script generator](https://github.com/RossKU/rusty-kaspa/blob/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd/crypto/txscript/tests/stwo_cairo_verifier.rs#L2385-L2400) selects weights, a range of proof data and the number of columns. This is the code that emits the instructions above.

```rust
g.pick(&format!("W{gi}_{t}"));
g.read(leaf_sec[*t] + j * 4 * v.n_cols[*t] + 4 * lo, 4 * span);
g.num(*span as i64);
g.num(1);
g.op(OpFieldDot, 4, Some(fw));
if n > 0 {
    g.f(OpFieldAdd);
}
```

The [handler in Ross’s fork](https://github.com/RossKU/rusty-kaspa/blob/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd/crypto/txscript/src/opcodes/mod.rs#L1758-L1767) takes the two dimensions and operands from the stack, charges the operation and calls `field.dot(&a, &b, n, m)`.

**Hybrid.** The [source exporter](../../current/lab/sources.py#L37-L70) records the widths of both operands and whether the operation uses a bit selector. It preserves the surrounding Script. The [Rust test](../../current/lab/src/conformance.rs#L1105-L1116) rebuilds the entire verifier from this export and checks every byte against the archive.

```rust
let ir = fs::read(format!("{dir}/stwo-15.ir")).unwrap();
let (source, dictionary) = regions::source(&ir);
let program = regions::compile(&source, &dictionary, &payload, "stwo-15", "reference");
let archived = fs::read(format!("{dir}/../../reference/stwo-15-v2.bin")).unwrap();
assert!(program == archived, "Stwo 15 script changed");
```

[`regions::source`](../../current/lab/src/regions.rs#L307-L339) calls the [arithmetic compiler](../../current/lab/src/compiler.rs) and reuses identical programs. [`regions::compile`](../../current/lab/src/regions.rs#L137-L305) encodes the buffer operations and replays the result to check the stack. The lab uses the payload for that replay. The formula comes from the generator. Both implementations follow the same Stwo verification schedule.

### Open block 1

These 38 bytes start at byte 129 of the hybrid redeem script. The first ten give the modulus, flags, widths and counts. The next 24 encode eight gates. The last four name the outputs.

```text
ff ff ff 7f  02 04 01 04 00 08     modulus 2147483647, four weight words, one value word
02 07 0b     00 03 0c              r12 = r7  × r11      r13 = r3 + r12
02 08 0b     00 04 0e              r14 = r8  × r11      r15 = r4 + r14
02 09 0b     00 05 10              r16 = r9  × r11      r17 = r5 + r16
02 0a 0b     00 06 12              r18 = r10 × r11      r19 = r6 + r18
0d 0f 11 13                        next state = r13, r15, r17, r19
```

The [reference interpreter](../../current/lab/src/verifier/adapters/reference.rs#L157-L214) starts the four running sums at zero. In the first column it multiplies weight coordinate `1580379727` by value `1736547141`. The first sum becomes `2116942310` after reduction modulo `2147483647`. After column 152 both implementations export the same 16 bytes.

```text
3f 8a 8d 2b  84 63 c3 71  22 e3 07 3d  4f d6 ac 50
```

The [lab price](../../current/REFERENCE.md#failure-and-charging-order) is `32 + 2432 + 608 + 152 × 4² = 5504` vector ticks. The [Rust test](../../current/lab/src/conformance.rs#L1141-L1186) reads the actual stack and counter before and after each fragment.

**Why bother sending the gates?** A verifier author can change the formula inside the repeated calculation, subject to its operation and size limits. The hardcoded design allows composing existing opcodes. A new single native instruction would need consensus support. The [changed-formula test](../../current/lab/src/conformance.rs#L825-L862) shows an arithmetic example outside Stwo. Changing Stwo’s formula itself would change what proof it checks.

### Where the other two hardcoded opcodes went

In the same query, the verifier folds proof values into a smaller set to check that the proof describes a polynomial of the required degree. Here is part of that FRI check. These are [hardcoded instructions](stwo-15-hardcoded.asm#L4491-L4504) and [decoded operations inside region 30](stwo-15-hybrid.asm#L3311-L3312). Region numbering starts at zero. The region also contains work before and after this excerpt.

| Hardcoded Script at bytes 29,536–29,629 | Decoded work inside `OpRegion` |
|---|---|
| `[1, −1] 2 5 OpFieldDot` | Block 1 forms five differences modulo the field. |
| `[14,29,44,59,74] 4 OpGather` | The region reads five four-byte elements. The indices fit in a byte each. |
| `1 0 1 5 OpFieldBitProduct` twice, separated by `OpSwap` | Blocks 7 and 0 perform the two multiplications. The selector is 1, so each row takes its factor. |
| `OpCat` then an index list and `16 OpGather` | Combine the values, then group the two original elements and their correction into triples. |
| `[1,1,1] 3 5 OpFieldDot` | Block 1 sums each triple, yielding five values. |

Brackets above decode literal data. Stack shuffles are omitted. The compiler can refer to earlier buffers directly. Indexed reads, selectors, widths, error order and limits are still consensus rules.

### The Merkle check is identical

Both scripts later authenticate those same 608 proof bytes. This entire 35-byte sequence is identical at [hardcoded offset 29,796](stwo-15-hardcoded.asm#L4572-L4579) and [hybrid offset 29,993](stwo-15-hybrid.asm#L3376-L3383).

```text
0 43536 44144 OpTxPayloadSubstr     empty hash prefix and the same leaf
OpBlake2s                            hash the leaf
2 OpPick                             copy the query index
52656 53520 OpTxPayloadSubstr       read 27 sibling hashes of 32 bytes
OpSwap 27 1 OpHashChain              follow the path using BLAKE2s
6400 6432 OpTxPayloadSubstr          read the expected root
OpEqualVerify                        reject if the roots differ
```

For query index 18,983,161 the 27 steps produce root `86f6481b11955312576231cd67b2e23f49be3220b3e697089e345d57a7638283`, the 32 bytes at payload offset 6,400.

The [negative test](../../current/lab/src/conformance.rs#L1188-L1197) flips one bit at payload offset 52,656. Both complete scripts reject the changed proof with `VerifyError`. Each has its own script hash and host charges. For consensus, [all execution modes for identical bytes](../../DETERMINISM.md) must agree on the first error, state, outputs and charges at every budget.

## SP1 batching

The second example is the **entire batching check** extracted from SP1’s BaseFold verifier. It checks a weighted sum across 86 values from two commitments. It covers one section of SP1. The [upstream generator](https://github.com/RossKU/pqhf/blob/7d7e10a3f2b23bd75e4b72ae5e067be8e4a524c6/bench/sp1/kaspa/sp1_parts.rs#L942-L968) takes the coefficients, values and claimed result. The [lab exporter](../../current/lab/sources.py#L8-L35) supplies them from a captured proof.

These are **both complete scripts**, using names for four literal byte strings. `P` is the four-byte modulus, `T` the 26-byte field description, `D` the 38-byte arithmetic program and `R` the 22-byte region. Expand every literal in the [hardcoded listing](sp1-Tower-batch-hardcoded.asm) and [hybrid listing](sp1-Tower-batch-hybrid.asm).

```text
Hardcoded · 58 bytes                    Hybrid · 99 bytes
                                         D OpDefinePlans
P T OpFieldDefine                        P T OpFieldDefine
0 1376 OpTxPayloadSubstr                 R OpRegion
1376 1720 OpTxPayloadSubstr
86 1 OpFieldDot
1720 1736 OpTxPayloadSubstr
OpEqualVerify                            OpEqualVerify
OpTrue                                   OpTrue
```

`R` reads the first 1,376 bytes as 86 four-word coefficients and the next 344 bytes as 86 values. It calls block 0 and exports the sum followed by the last 16 payload bytes. The existing `OpEqualVerify` compares the two.

```text
00 02                keep the existing stack and append two results
01 00 e0 0a          buffer 0 = payload[0..1376]
01 e0 0a d8 02       buffer 1 = payload[1376..1720]
d0 00 01 56 01       buffer 2 = block 0 on both buffers, 86 columns and one row
01 b8 0d 10          buffer 3 = payload[1720..1736]
02 03                export buffers 2 and 3
```

**The same eight gates work in both verifiers.** Only the first four bytes of the 38-byte program differ. Stwo uses `ff ff ff 7f` (2,147,483,647). SP1 uses `01 00 00 7f` (2,130,706,433). The proof layouts, number of columns and surrounding checks differ. In SP1 the [computed and claimed values](../../current/lab/src/conformance.rs#L1199-L1228) both equal `62 84 dc 16 91 7c fb 73 63 65 8f 5f c5 df 8e 07`.

## Execution cost

All three columns use host fusion. A jet is an optional native routine for a recognized arithmetic program. The generic hybrid runs the compiled gates. Enabling recognition lets the hybrid [call the same Rust arithmetic](../../current/lab/src/verifier/adapters/region.rs#L211-L236) as the hardcoded opcode. The script bytes stay identical across those two hybrid modes.

| Metric | Hardcoded (`transparent`) | Hybrid, jets off (`v2_fused`) | Hybrid, jets on (`v3`) |
|---|---:|---:|---:|
| Stwo 15 full script, median | 2.447 ms | 2.077 ms | 2.026 ms |
| Peak incremental live Rust heap | 137,312 bytes | 149,993 bytes | 155,993 bytes |
| Redeem script | 64,617 bytes | 62,938 bytes | 62,938 bytes |
| SP1 batching only, median | 2.500 µs | 4.375 µs | 4.583 µs |
| Peak incremental live Rust heap | 2,368 bytes | 1,556 bytes | 2,132 bytes |
| Redeem script | 58 bytes | 99 bytes | 99 bytes |

[Recorded measurements](../results/refactor.csv) use the post-refactor run on a virtual Apple M3 Max, macOS ARM64, Rust 1.95.0 release. Each case had 101 timed repetitions and separate allocator runs. The Stwo payload is 134,256 bytes. The SP1 section payload is 1,736 bytes.

The hybrid with jets used 17.2% less time and 13.6% more peak heap on Stwo. SP1 batching used 83.3% more time for a single call. The 40-byte installation alone is substantial for that short script. These results say little about a new proof system. [The separate forced-native experiment](../hybrid.md#how-much-does-generality-cost) isolates arithmetic dispatch from the rest of the encoding.

## Run the verifiers

From the repo root with the [build tools installed](../../README.md#run-the-checks), run the following command.

```bash
bash scripts/benchmark.sh conformance
```

The [two Rust tests](../../current/lab/src/conformance.rs#L1077-L1228) execute the redeem scripts in the lab’s Kaspa script engine and check the hybrid compiler output against the archive. They write the listings and captured inputs into the printed run’s `lab/results/`. The same suite verifies the original fixtures, altered payloads and budget boundaries. This is research code with partial pricing. It supplies no proof of network eligibility, verifier soundness or universal determinism.

Use `python3 scripts/check_examples.py <run-directory>` with the directory printed above to check the four listings, captured inputs and HTML script bytes against your run.

For the generator sources, the run contains `rk/crypto/txscript/tests/stwo_cairo_verifier.rs` and `pqhf/bench/sp1/kaspa/sp1_parts.rs`. [Run `bash lab/sources.sh`](../../current/lab/sources.sh) inside that disposable run to regenerate the Stwo typed exports and SP1 fixtures from the pinned sources. Use Rust 1.95.0. The [source and license notes](../../current/README.md#source-and-license-notes) identify RossKU’s original implementations and the measurement patches.
