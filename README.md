# Kaspa verifier lab

**With the hybrid, an author can change the formula inside a loop without adding a Kaspa opcode.** The hardcoded Stwo script calls `OpFieldDot`. The hybrid Stwo script supplies the multiply-and-add steps and tells Kaspa how many times to repeat them.

In this Rust lab, both scripts check the same [134,256-byte proof payload](current/lab/fixtures/stwo-15-0.dat). Both pass. Flipping one bit in a sibling hash makes both fail.

[EIP-6690](#modular-registers-from-eip-6690) shows how to reuse intermediate values. [Cairo’s arithmetic circuits](#arithmetic-circuits-from-cairo) show how to reuse the same wiring with new inputs.

[Read the hardcoded script](docs/scripts/stwo-15-hardcoded.asm#L4222-L4225) · [Read the hybrid script](docs/scripts/stwo-15-hybrid.asm#L3300-L3301) · [See the Rust test](current/lab/src/conformance.rs#L1105-L1197) · [See both SP1 scripts](docs/scripts/README.md#sp1-batching)

## One Stwo proof, two verifier scripts

In the first of 15 queries, the verifier reads 152 values from one leaf of a Merkle tree. It multiplies each value by a weight and adds the products together. The next instruction, `OpFieldAdd`, consumes the result.

![Stwo's first query. OpFieldDot and a call to block 1 inside OpRegion return the same 16 bytes for 5,504 vector ticks.](docs/figures/verifier-scripts.svg)

These are the **exact 17 bytes** for that calculation in each redeem script. The hybrid also installs its eight arithmetic programs once at the start of the script.

```text
Hardcoded   01 27 79 03 10 aa 00 03 70 ac 00 b8 02 98 00 51 e1
Hybrid      0f 00 01 01 90 d4 02 e0 04 91 a7 00 98 01 01 01 ec
```

| What changes | Hardcoded opcodes in Ross’s fork | Proposed hybrid |
|---|---|---|
| Where the formula lives | Kaspa’s Rust implementation of `OpFieldDot` | The script’s block 1, installed by `OpDefinePlans` |
| How the script runs it | `152 1 OpFieldDot` | `OpRegion` calls block 1 for 152 columns and one row |
| How the author changes it | Compose other Script operations or propose a new native instruction | Change the gates in the block and publish a new script, within the existing limits |
| Extra opcodes used by these Stwo scripts | **10** = seven shared + `OpFieldDot`, `OpFieldBitProduct`, `OpGather` | **9** = seven shared + `OpDefinePlans`, `OpRegion` |

**Why hybrid?** Kaspa Script still checks the proof’s hashes, field operations and final assertions. Small programs inside the script handle repeated arithmetic. In Stwo 15, 157 regions run 577 dot products, 729 selected products and 179 indexed reads. The script can reuse a result directly in the next calculation.

[Follow the real scripts through the arithmetic and Merkle check](docs/scripts/README.md) or [download the interactive walkthrough](docs/scripts/compare.html) to step through the actual inputs.

### Both scripts for the SP1 batching check

This complete section of the SP1 verifier combines 86 values, then compares the sum with a claim from the proof. Both scripts use `P` and `T` for the same field settings. `D` holds one program and `R` tells it which bytes to read.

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

[Hardcoded script with every literal](docs/scripts/sp1-Tower-batch-hardcoded.asm) · [Hybrid script with every literal](docs/scripts/sp1-Tower-batch-hybrid.asm) · [Rust test](current/lab/src/conformance.rs#L1199-L1228)

`R` reads the weights, values and claim. It exports the computed sum and the claim for `OpEqualVerify`. **SP1 and Stwo use the same eight gates for this sum.** Only the modulus differs in the [38-byte program](docs/scripts/README.md#open-block-1).

### What does that cost?

| Metric | Hardcoded | Hybrid |
|---|---:|---:|
| Stwo 15 full verifier, script bytes | 64,617 | 62,938 |
| Stwo 15 median time | 2.447 ms | 2.026 ms |
| SP1 batching section, script bytes | 58 | 99 |
| SP1 batching median time | 2.500 µs | 4.583 µs |

Stwo used **17.2% less time** with the hybrid. It reuses eight programs across 1,306 calls. SP1 batching installs one program for one call and took **83.3% longer**. Payload sizes are unchanged at 134,256 bytes for Stwo and 1,736 for this SP1 section.

These are [medians from one run](docs/results/refactor.csv) of 101 repetitions per case on macOS ARM64, virtual Apple M3 Max, Rust 1.95.0 release. Both paths use **fusion** to run adjacent Script instructions together. The hybrid also recognizes known programs and calls native Rust routines. [Compare with recognition off](docs/scripts/README.md#execution-cost). Neither optimization changes the scripts or requires an opcode.

**Adoption is a proposal.** [Kaspa v2.3.0](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/opcodes/mod.rs#L1508-L1526) treats the experimental byte values as unknown. Executing the three archived hybrid Stwo scripts unchanged requires nine additional instructions and a consensus upgrade. The author encodes the script offline. Kaspa runs it in Rust without the author’s compiler, prover or zkVM.

## Where the hybrid comes from

### Modular registers from EIP-6690

Jared Wasinger, Alex Beregszaszi, Vitalik Buterin, Radosław Zagórowicz and Paweł Bylica proposed [EVMMAX in Ethereum Improvement Proposal 6690](https://eips.ethereum.org/EIPS/eip-6690). We borrowed their idea of choosing a modulus once and keeping intermediate values in numbered slots called **registers**. The next operation reads the product directly, saving a trip through the main stack.

![The EVMMAX proposal uses MULMODX and ADDMODX under one modulus. In Stwo block 1, gate 02 07 0b writes r12 and gate 00 03 0c reads it.](docs/figures/evmmax.svg)

In [Stwo block 1](docs/scripts/README.md#open-block-1), `ff ff ff 7f` sets the modulus to 2,147,483,647. Every operation keeps the remainder after division by that number. Follow the green path.

1. `02 07 0b` multiplies the first weight coordinate in `r7` (1,580,379,727) by the proof value in `r11` (1,736,547,141). The remainder **2,116,942,310** goes into `r12`.
2. `00 03 0c` adds `r12` to the running sum in `r3`. The sum starts at zero, so `r13` holds **2,116,942,310**.

EVMMAX proposes wide registers and programmable steps between them. Our [Rust interpreter](current/lab/src/verifier/adapters/reference.rs#L144-L214) reads four-byte little-endian values in a fixed order. Kaspa needs no EVM opcodes.

### Arithmetic circuits from Cairo

The [Cairo team](https://github.com/starkware-libs/cairo/blob/main/corelib/src/circuit.cairo) separates the wiring of an **arithmetic circuit** from the values it processes. A gate performs one operation. A wire tells it which value to read. See Ilya Lesokhin’s [addition gate](https://github.com/starkware-libs/cairo/pull/5495) and [circuit evaluator](https://github.com/starkware-libs/cairo/pull/5545).

In the [Cairo Book example](https://www.starknet.io/cairo-book/ch12-10-arithmetic-circuits.html) contributed by [Julio](https://github.com/cairo-book/cairo-book/pull/971), `a × (a + b)` uses `a` twice. Here is [our encoding](docs/hybrid.md#1-the-arithmetic-graph-computes-a-value) with inputs 4 and 7.

![The input 4 feeds both gates. Adding 7 produces 11. Multiplying 4 by 11 gives 44.](docs/figures/gates.svg)

This Stwo verifier represents a weight in [QM31](https://github.com/RossKU/rusty-kaspa/blob/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd/crypto/txscript/tests/stwo_cairo_verifier.rs#L56-L64) as **four numbers** called coordinates. One proof value multiplies all four. The green row repeats the EVMMAX comparison’s multiply and add.

![Arithmetic DAG of Stwo block 1. The four products of r11 and r7 through r10 go into r12, r14, r16 and r18. Adding the running sums in r3 through r6 gives r13, r15, r17 and r19.](docs/figures/arithmetic-dag.svg)

This is a **directed acyclic graph (DAG)**. Arrows point from values to gates that use them. The [decoder rejects gates](current/lab/src/verifier/adapters/reference.rs#L65-L79) that read their own result or a later register. No path can circle back. Kaspa’s blockDAG is a separate graph of blockchain blocks.

**Where does the loop live?** Outside the graph. `OpRegion` runs it once per column, carrying the four sums into the next column. [Step through](docs/scripts/compare.html) 152 columns for Stwo or 86 for SP1 batching. The [region graph](docs/hybrid.md#2-the-buffer-graph-connects-calculations) connects whole buffers and sends selected results back to Script.

### What we combined in Kaspa Script

We built on [RossKU’s verifier, fixtures and measurements](current/README.md#source-and-license-notes). Our [compiler](current/lab/src/compiler.rs) encodes the circuit as gates. `OpDefinePlans` installs it once and `OpRegion` supplies the inputs and repeat count. Each circuit has [at most 256 registers](current/REFERENCE.md#decode-and-execute-v2). Gates can add, subtract and multiply. Hashing stays in Script.

[Simplicity’s jets](https://docs.simplicity-lang.org/documentation/jets/) inspired an optional shortcut. A node can recognize the complete program and run equivalent native code. [Our version](docs/hybrid.md#why-jets-matter) keeps every gate in the script and charges the same amount either way.

## 1. Which opcodes would we add?

Each instruction has a one-byte code. The values below are experimental.

**Programmable arithmetic**

1. `0xeb OpDefinePlans` installs a list of arithmetic programs called the dictionary. Kaspa checks each program’s modulus, input widths, state and sequence of add, subtract and multiply operations.
2. `0xec OpRegion` reads values from the stack or transaction payload, selects and combines buffers, runs those programs over rows of data and puts the requested results back on the stack.

**Field arithmetic used by the surrounding script**

3. `0xe0 OpFieldDefine` sets the field modulus and extension parameters.
4. `0xdc OpFieldAdd` adds two field elements.
5. `0xdd OpFieldSub` subtracts one field element from another.
6. `0xde OpFieldMul` multiplies two field elements.
7. `0xe2 OpFieldInv` computes the multiplicative inverse or fails if none exists.

**Hashing used by the surrounding script**

8. `0xdb OpBlake2s` computes a BLAKE2s-256 digest.
9. `0xdf OpHashChain` runs a sequence of hash steps, including walking a Merkle path using sibling hashes.

Why nine? The [instruction audit](current/lab/src/conformance.rs#L909-L976) finds all nine in each of the three hybrid Stwo scripts. The two programmable opcodes are the core of the design. The existing scripts still call the seven field and hash instructions directly. A different encoding might need fewer.

Dot products and selected products are programs inside the script. Indexed reads happen inside `OpRegion`. These scripts make no call to `OpZkPrecompile`.

## 2. What tools does a verifier author need?

1. **An offline script builder.** The author describes the verifier's arithmetic and data layout. The builder encodes the programs, the regions and the surrounding Script checks. The lab has Rust building blocks in [compiler.rs](current/lab/src/compiler.rs) and [regions.rs](current/lab/src/regions.rs). We still need a reusable library that validates and encodes programs, estimates cost and integrates with Kaspa’s [ScriptBuilder](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/script_builder.rs#L101-L117).
2. **A proof producer and transaction builder.** The proof system produces its usual proof. The application encodes the proof and public inputs using the layout the script expects. In the lab a previous output commits to the redeem script's hash. The spending transaction supplies that script and a separate payload.
3. **A local checker.** Run the entire script with known valid and invalid payloads in the [lab’s Kaspa script engine](current/lab/src/driver.rs#L57-L88) using [reference mode](current/lab/src/conformance.rs#L141-L192). Check charges and transaction size before submitting anything.

Authors can write the bytes directly. There is no required source language, Cairo compiler, EVM or vendor SDK. A new proof format needs its own verifier logic and encoding. The lab has no universal proof-to-Script compiler.

## 3. What code goes into Kaspa?

1. **Register the nine instructions** in `crypto/txscript/src/opcodes/mod.rs`. Implement the seven field and hash operations and wire the two new handlers to [`define_plans` and `execute_region`](current/lab/src/verifier/adapters/kaspa.rs).
2. **Add a bounded interpreter** to `kaspa-txscript`. Validate every program and buffer access. Keep the field and program list local to the script. Return the exact result bytes or the first error. [reference.rs](current/lab/src/verifier/adapters/reference.rs) defines the two hybrid instructions.
3. **Charge for every operation.** Connect decoding, arithmetic, hashing, buffer work and memory limits to Kaspa's script budget. The [lab meter](current/lab/src/verifier/domain/meter.rs) covers only part of this work. Production prices remain open.
4. **Activate the rules through consensus.** Keep old behavior before activation. Pass the active rules into the script engine during transaction validation. Verify the same bytes, failures and charges across supported builds and CPUs.
5. **Keep speedups optional.** A jet runs equivalent native Rust code for an exact match. Fusion groups adjacent Script instructions. Both must preserve the script, price and result. Neither needs an opcode.

[Implementation checklist with upstream files, lab code and missing work](docs/adoption.md)

## 4. Follow one transaction

For a minimal example of how a previous output commits to a verifier, strip the proof down to one arithmetic rule.

The [executable Rust example](current/lab/src/conformance.rs#L774-L823) builds a 46-byte script. The payload must encode one unsigned four-byte little-endian integer `x` below 2,147,483,647. The script checks `7 × x = 28` modulo 2,147,483,647. This example only needs `OpDefinePlans` and `OpRegion` in addition to existing Script instructions. The test uses a simulated output. **Anyone can supply 4.** This example checks arithmetic only and has no signature or recipient check.

![The author builds a script, the output commits to its hash, the spender supplies 4, and Kaspa checks that 4 times 7 equals 28.](docs/figures/adoption.svg)

With a payload of 5 the script computes 35 and fails the final equality check. A payload of the wrong length fails before arithmetic. The [byte walkthrough](docs/adoption.md#3-check-one-spend-from-bytes-to-verdict) shows why the input must already be in range.

The lab measures the arithmetic in **vector ticks**, separately from Kaspa’s script budget. This call [costs 41 ticks](current/REFERENCE.md#failure-and-charging-order) for 32 fixed ticks, 8 input bytes and one multiplication unit. With only 40 ticks available the call fails before multiplication.

## What remains before deployment?

**Consensus determinism is mandatory.** The lab has differential tests and partial proofs. A complete price schedule, implementation equivalence proofs, validation on independent machines and a network activation decision remain open. Only the smallest of the three Stwo transactions fits the [pinned host's size budget](docs/hybrid.md#does-the-transaction-fit).

[Reference rules](current/REFERENCE.md) · [Conformance evidence](current/CONFORMANCE.md) · [Determinism checklist](DETERMINISM.md) · [Architecture](docs/architecture.md#rust-boundaries) · [Glossary](GLOSSARY.md)

[Illustrated guide](docs/hybrid.md) · [Performance and size](docs/hybrid.md#how-much-does-generality-cost) · [Interactive example](docs/hybrid.html) for changing the arithmetic or budget offline

## Run the checks

From the project root, use Python 3.10+, Bash, Git, tar, sha256sum, a C toolchain and Rustup. Cargo needs crates.io or a populated cache. The optional model checks use the Z3 command-line tool.

```bash
python3 scripts/verify.py --results-only
rustup toolchain install 1.95.0 --profile minimal
bash scripts/benchmark.sh conformance
python3 scripts/proofs.py
```

Look for `stwo_verifier_scripts_contract` and `sp1_batch_scripts_contract`. They print the results and write [four full script listings](docs/scripts/) to the run’s `lab/results` directory. The smaller `payload_verifier_contract` prints its 46 script bytes. Conformance also checks program identities, pinned host tests and fixed fingerprints. Smoke and full run those checks before measuring. For comparable performance data use one matched full run on native x86-64 Linux. Leave CPU pinning unset on macOS.

```bash
bash scripts/benchmark.sh smoke
bash scripts/benchmark.sh full
```

Each invocation rebuilds in a fresh directory under `runs/` and prints its path. Smoke measures each case once. Full measures 101 repetitions. Both include warmups, negative checks, separate allocator passes and reference comparisons. Set `CPU` and `WHIR_CPU` only for Linux CPU pinning. Find `summary.csv`, `paired.csv` and `meters.csv` under the run’s `lab/results/`. The Rust toolchain and caches are external. Each iteration pins upstream snapshots in its vendor directory.

## Verify the unmodified import

Check every original file against the checksums pinned at `467138b` without touching the working tree.

```bash
archive=$(mktemp -d)
git archive 467138b | tar -x -C "$archive"
(cd "$archive" && python3 scripts/verify.py)
```

On the development branch, `--results-only` checks the inputs and reconstructs the three saved tables and original report. It does not execute Rust. The archived commentary applies only to the original run.

## Repository map

- [current](current/README.md) contains the Rust code, host patch, scripts, proof inputs, source attribution and licenses.
- [current/reference](current/reference/) holds immutable scripts, samples, meter records and logs. [The V3 report](current/Benchmark-v3.md), [original CSV](current/Verifier-results-v3.csv) and [short summary](current/Telegram.txt) describe the archived run.
- [docs](docs/) contains the [refactor report](docs/refactor.md) and [execution rules](docs/adr/0001-verifier-execution.md).
- [history/v1](history/v1/README.md) and [history/v2](history/v2/README.md) preserve earlier experiments. [research](research/Verifier-Instruction-Sets.md) contains the initial design study and workload calculator. The calculator can fetch a pinned RISC Zero file.
- [checks](checks/) holds the one-round Linux rerun. Use the 101-round archive for performance conclusions.

The three ZIPs are unpacked in their corresponding directories. The top-level checksums cover the original distribution except the list itself.
