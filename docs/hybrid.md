# A verifier can change its arithmetic without changing the node

A proof-system developer wants to use a new formula. With the hybrid, they can put that formula in the verifier script. A node that understands the language can execute it on day one. Later, a client developer can add a faster implementation for that exact formula. Existing scripts keep their meaning and price.

**The proposal is to standardize a bounded way to describe calculations.** We are willing to pay a small execution cost for that flexibility. The [measurements](#how-much-does-generality-cost) show where that trade works and where it breaks down. This is a Rust experiment in a modified Kaspa interpreter. Activating any new script rules would require consensus agreement.

[Download the interactive example](hybrid.html) and open it locally. Try changing one gate or lowering the budget by one tick. The page illustrates the expected results. The [Rust tests](../current/lab/src/conformance.rs) run the actual verifier under the [reference rules](../current/REFERENCE.md).

[Opcode comparison](#which-opcodes-are-we-comparing) · [Two graphs](#two-graphs-two-jobs) · [Jets](#why-jets-matter) · [EIP and Cairo](#which-ideas-came-from-where) · [Performance](#how-much-does-generality-cost) · [Size](#does-sending-the-program-make-scripts-bigger)

## Which opcodes are we comparing?

**The design question is what a future consensus rule should specify.** A proof verifier, a vector operation and a programmable arithmetic block solve different parts of the problem.

| Design | Example instruction | What consensus defines | What a verifier author can change |
|---|---|---|---|
| Released Kaspa v2.3.0 | `OpZkPrecompile` (`0xa6`) | A set of tags and their specific verification procedures | Supply inputs for a supported procedure. A new tag needs consensus support. |
| Ross's fork | `OpFieldDot` (`0xe1`), `OpFieldBitProduct` (`0xea`), `OpGather` (`0xe8`) | Two named vector calculations and an indexed read | Compose those operations and the rest of Script. A different calculation may take several operations. |
| Hybrid experiment | `OpDefinePlans` (`0xeb`), `OpRegion` (`0xec`) | Bounded arithmetic gates, iteration, selectors, buffer operations and exports | Describe a different calculation inside the repeated block, even when there is no matching native routine. |

[Kaspa v2.3.0](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/opcodes/mod.rs#L780-L807) still implements the dedicated ZK opcode and marks it deprecated for new scripts. The Groth16 tag (`0x20`) uses the BN254 elliptic curve. The RISC Zero Succinct tag (`0x21`) has a separate [STARK verifier advisory](https://github.com/risc0/risc0/security/advisories/GHSA-g6qg-9j8p-7j87). The [release removed the ZK SDK](https://github.com/kaspanet/rusty-kaspa/releases/tag/v2.3.0). The hybrid requires neither tag, regardless of any future change in activation.

**Why avoid relying on that opcode?** A new proof system may change the arithmetic, field or proof format. The hybrid format can express supported calculations without naming a vendor, a proof system, a curve or a verification tag. It specifies a modulus and operations. Any new proof rules still require their own soundness review. Deterministic execution alone cannot establish that a verifier rejects invalid proofs.

### What the Stwo scripts actually use

[Compare the complete verifier scripts](scripts/README.md). The walkthrough follows the same 608 bytes through a weighted sum and the later Merkle check. It also shows both complete SP1 batching scripts.

The following counts come from parsing the [original](../current/lab/fixtures/stwo-15-0.bin) and [hybrid](../current/reference/stwo-15-v2.bin) Stwo 15 scripts. The [Rust test](../current/lab/src/conformance.rs) decodes each instruction so bytes inside pushed data never count as opcodes.

| Top-level instructions in Stwo 15 | Ross | Hybrid | Where the work goes |
|---|---:|---:|---|
| `OpZkPrecompile` | 0 | 0 | Neither script calls a built-in proof verifier. |
| `OpFieldDot` | 577 | 0 | Blocks compute running sums of products. |
| `OpFieldBitProduct` | 729 | 0 | Blocks update state under a selector. |
| `OpGather` | 179 | 0 | Regions still perform 179 indexed reads. |
| `OpDefinePlans` | 0 | 1 | One dictionary holds eight blocks. |
| `OpRegion` | 0 | 157 | The regions make 577 + 729 = 1,306 block calls. |

**Seven other instructions remain in both encodings** for all three Stwo fixtures. The pinned fork supplies `OpBlake2s`, `OpHashChain`, `OpFieldDefine`, `OpFieldAdd`, `OpFieldSub`, `OpFieldMul` and `OpFieldInv`. [Released Kaspa v2.3.0](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/opcodes/mod.rs#L1508-L1526) treats those byte values and the experimental vector and region instructions as unknown.

That gives ten distinct instructions outside the release for Ross's Stwo scripts and nine for the hybrid scripts. Enabling just the two hybrid instructions would still leave seven missing dependencies for these scripts. The region language itself also needs validation, limits and pricing.

## What changes for a verifier author?

Imagine two teams verifying different proofs. Both need a dot product. One team later changes its calculation to `a × (a + b)`. Neither team needs a vendor ID in the arithmetic program.

1. **The author supplies the calculation.** The compiler writes small programs called arithmetic blocks into a script-local list called a dictionary. The script commits to the operations. The proof supplies values to check. In the lab's pay-to-script-hash transactions, changing the program also changes the script commitment.
2. **Every implementation of the proposed language needs a general evaluator.** It can execute each valid block from its definition. The pinned Kaspa host still handles branching, hashing, scalar field arithmetic and final checks.
3. **The implementation can accelerate known blocks.** When recognition is enabled, the evaluator matches the full definition against fixed templates. Native routines are part of the software. A script can only supply data and instructions from the language.

**How to read the diagram.** The [test harness](../current/lab/src/conformance.rs) runs the same transaction in several modes within one executable. The diagram shows two of those runs, `reference` and `auto`. Comparing them with the same script, context and budget is a differential test.

![One verifier runs the same bytes in reference and auto modes. Both must return 28 for 41 ticks.](figures/hybrid.svg)

With the same version, options, mode and script, two instances make the same recognition decision. The [mode](../current/lab/src/verifier/application/mod.rs) determines whether the evaluator performs the [byte comparison](../current/lab/src/verifier/adapters/recognition.rs). The matcher has no CPU feature input. A new release could add a template, but every supported implementation must still agree on outputs, errors, state and charges.

**What makes this hybrid?** Kaspa Script runs the surrounding verifier. Small arithmetic programs handle repeated calculations. The [first prototype](../history/v1/Benchmark.md#experiment) already did this before native recognition existed. V2 connects calculations through shared buffers. Every example below works with recognition and fusion switched off.

**Two optional optimizations** address different costs. Recognition replaces one known calculation with an equivalent native routine. Host fusion reduces the cost of parsing and dispatching adjacent Script instructions. The lab can fuse Ross's original instructions without changing their bytes.

## What exactly would consensus have to understand?

We want efficient dot products, selected products and indexed reads. Our proposal differs from [Ross's three operations](../history/v1/Benchmark.md#experiment) on what to fix in consensus. Ross names the two vector calculations directly. The lab represents those computations at two levels. An **arithmetic block** describes what to do with numbers. A **region** describes how to get the input buffers, connect operations and return results to Script.

| Ross operation | Hybrid representation | What remains part of the rules |
|---|---|---|
| `OpFieldDot` | Start at zero. For each column add the product of the two inputs to the running total. | Modular gates, state and row/column order |
| `OpFieldBitProduct` | Start with an input value. Multiply by a factor when its selector bit is set. | Selector semantics, including validation of skipped factors |
| `OpGather` | Read elements from a buffer by index inside a region. | Widths, index bounds and the all-ones zero-fill marker |

**What is actually more general?** Ross's Script can already compose scalar additions and multiplications. The advantage here is that the author can change the formula **inside the loop**. For example, the same block interface can compute either a running dot product or `a × (a + b)` for each of many independent rows. Both formulas use the same two host instructions. Only the first has a native template today.

That flexibility has a cost. Every implementation must validate a small program and handle its register limits and failure rules. Indexed reads and selectors also have explicit semantics. A smaller number of top-level opcodes does not establish a simpler consensus specification.

The [experimental host patch](../current/lab/host.patch) exposes two entry points for this format.

| Byte | Host operation | Effect |
|---|---|---|
| `eb` | `OpDefinePlans` | Pop and validate a dictionary of arithmetic blocks for this script. |
| `ec` | `OpRegion` | Pop a region, read inputs, call blocks and export selected buffers to the stack. |

V2 defines these bytes. V3 runs the same bytes with recognition and host fusion enabled. `ed` forces the host arithmetic routines in a benchmark control. The earlier `e4/e5` pair belongs to V1. Ordinary nodes do not activate these lab rules by reading a script.

## Two graphs, two jobs

A **directed acyclic graph** (DAG) connects operations by their data dependencies. Each arrow goes from a value to a calculation that uses it. No operation can depend on its own result. This is a graph of calculations, unrelated to the ordering of Kaspa blocks.

### 1. The arithmetic graph computes a value

Take the expression `a × (a + b)` from [Cairo's arithmetic circuit example](https://www.starknet.io/cairo-book/ch12-10-arithmetic-circuits.html). Use 4 and 7 in the lab, with modulus 2,147,483,647. The first gate adds them. The second multiplies the sum by the original 4. The answer is 44.

![The input 4 feeds both the addition gate and the multiplication gate. The sum 11 feeds the second gate, which outputs 44.](figures/gates.svg)

Each register is a numbered place for a value. In this block, register 3 starts at zero and registers 4 and 5 hold the inputs. Gate destinations are implicit. The first gate writes register 6, the next writes register 7. Each three-byte gate names an operation and two earlier registers. The final byte selects the output.

The following examples all use the same [17-byte block format](../current/REFERENCE.md#decode-and-execute-v2). The gate bytes are hexadecimal. The result column is decimal.

| Block | First gate | Second gate | Result | Native Dot attempted at 41 ticks |
|---|---|---|---:|---|
| `0 + (4 × 7)` | `02 04 05` | `00 03 06` | 28 | Yes, when recognition is on |
| `0 + (4 + 7)` | `00 04 05` | `00 03 06` | 11 | No |
| `4 × (4 + 7)` | `00 04 05` | `02 04 06` | 44 | No |

Changing just the first gate's operation from `02` to `00` turns the first program into the second. A node that guessed “Dot” from the input widths would return 28 instead of 11. That would be a consensus failure.

**How much code is that?** Each [worked script](../current/REFERENCE.md#one-transaction-at-the-boundary) takes 39 bytes. Installing the dictionary uses 19 bytes (a push prefix, the 17-byte block and `eb`). Pushing the two inputs uses 10. Running the region uses 10 more (a push prefix, eight region bytes and `ec`). These are the bytes inside the redeem script.

The graph describes **one column**. A bounded outer loop copies the declared outputs into the next column's starting state. Each row starts fresh. This is how the language expresses a running sum or a selected product while each individual graph stays acyclic.

For a selected product starting at 3, factors 4 and 7 and selector `01` in binary, the first bit selects 4. The second bit skips 7. The result is 12. A skipped factor must still be a valid residue.

### 2. The buffer graph connects calculations

A region can pass the output of one operation to another without pushing each intermediate result onto the host stack. In this example the input is three four-byte words. A byte index of 255 requests a zero word. The read produces `[30, 10, 0]`. Dot multiplies those values by `[1, 2, 3]`.

![Gather produces a buffer for Dot, which returns 50. A budget of 108 retains the cost of the read and prevents the export.](figures/region.svg)

The **result 50** and the **read cost of 50 ticks** are a coincidence. Their units differ. The read costs `32 + 3 × (4 + 2)`. The arithmetic costs `32 + 12 + 12 + 3`. At 108 ticks, the first charge succeeds and the next fails. No result reaches the stack.

<details>
<summary>Decode the 12 region bytes from the Rust test</summary>

```text
03 01                 replace 3 stack items and export 1 result
05 82 81 04           gather four-byte words using one-byte indices → buffer 0
10 00 80 03 01        call block 0 on buffer 0 and the weights, 3 columns, 1 row → buffer 1
01                    export buffer 1
```

Here `80` means the top stack item, `81` the next and `82` the third. Local buffers start at `00`. The low six bits distinguish literals, slices, concatenation, indexed reads and block calls. The high bits can mark the final use of local inputs. See the [encoder](../current/lab/src/regions.rs) and [independent decoder](../current/lab/src/verifier/adapters/reference.rs).

</details>

## Why jets matter

A **jet** is a fast native implementation of a specified operation. For an arithmetic jet the slow definition answers “what does it mean?” The fast code answers “how can this node compute it cheaply?” The difficult part is establishing that the answers agree for every input, including failures.

In [Simplicity](https://docs.simplicity-lang.org/documentation/jets/), an integration fixes which jets programs can call. A jet can have a [lower protocol cost](https://docs.simplicity-lang.org/glossary/#jet) than its expanded expression. A program can name a jet compactly. The distinction matters when comparing size and price.

**The lab borrows the equivalence requirement.** It sends the complete arithmetic block. The script contains no jet ID and receives no discount for a match. A client can add or remove an equivalent implementation without changing the language. The cost of that freedom is that the block definition occupies script bytes and the generic path must be affordable on its own.

For example, today's client can compute `4 × (4 + 7) = 44` using the generic plan. Suppose a future client recognizes that exact block. With the same script, operands and 41-tick budget, both clients must still return `2c 00 00 00`. If the routine is faster, upgraded nodes benefit without the author republishing the verifier. Today's recognizer only attempts Dot in the first of the three examples.

### How recognition works in auto and V3

![After checking the call and charging for it, the compiled evaluator tries a matching native routine. An error uses the generic plan on the same debit. A successful native result goes straight to the caller.](figures/jet.svg)

1. **At installation** the [compiled evaluator](../current/lab/src/verifier/adapters/compiled.rs) checks each definition once when recognition is enabled. The [recognizer](../current/lab/src/verifier/adapters/recognition.rs) reconstructs candidate templates and compares the complete descriptor, including modulus, flags, widths, constants, wiring and outputs. A mathematically equivalent rearrangement can miss. Missing is safe because the generic program remains available.
2. **At execution** the [region evaluator](../current/lab/src/verifier/adapters/region.rs) validates the call shape and selector, debits the vector cost and applies the work limit for the original logical registers. Only then can it call native Dot or BitProduct.
3. **On a miss or native error** the compiled generic evaluator runs with that same debit. It establishes the result or the rejection. An error never gives the native routine permission to choose a different first failure. The independent scalar reference remains the comparison standard.
4. **On native success** the lab uses the output. It does not rerun the reference in production-style timing. A match identifies the intended formula. It cannot prove that the Rust routine computed it correctly. An incorrect successful result escapes fallback.

The decisive condition is agreement at **every budget**. Given sufficient host and plan budgets, all three two-gate examples above spend 41 vector ticks when funded. At 40 they retain both operands, spend zero vector ticks and fail with the vector budget error. The separate plan guard already records 25 bytes of dictionary and region work. Execution time, CPU architecture and recognition hits cannot change the answer.

The [tests](../current/lab/src/conformance.rs), [polynomial identities](../scripts/identities.py) and [Z3 models](../scripts/proofs.py) check different parts of that obligation. A hit counter records a native **attempt**. The lab has no complete [implementation equivalence proof](../current/REFERENCE.md#what-a-proof-still-has-to-show). Fast paths remain experimental.

## Which ideas came from where?

The [original research survey](../research/Verifier-Instruction-Sets.md) compares these designs. [Follow one Stwo product from registers to gates](../README.md#where-the-hybrid-comes-from) to see the contributors’ ideas in the script. The lab defines its own wire format, interpreter and experimental charging rules.

| Source | Idea used here | Where the designs differ |
|---|---|---|
| [Ethereum EIP-6690, EVMMAX](https://eips.ethereum.org/EIPS/eip-6690) | Specify a modulus, keep values in virtual registers and perform modular add, subtract and multiply without round trips through the main VM stack. | This stagnant proposal describes EVM contexts, wide operands, memory transfers and strided access. Our block carries a modulus from 3 through 2³¹−1, four-byte little-endian residues and a fixed row/column traversal. No EVM gas table or Montgomery encoding is imported. |
| [Cairo circuits](https://www.starknet.io/cairo-book/ch12-10-arithmetic-circuits.html) and the [Mod builtin](https://www.starknet.io/cairo-book/ch204-02-08-mod-builtin.html) | Describe arithmetic as connected gates. Keep the wiring separate from the values supplied at execution. | Cairo's builtin uses value and offset tables and can deduce missing operands in supported cases. The lab evaluates explicit forward gates on known inputs. It uses neither Cairo's proof machinery nor its 384-bit layout. |
| [Simplicity jets](https://docs.simplicity-lang.org/documentation/formal-verification/) | Give native acceleration a precise mathematical operation to match. | The compiled evaluator detects templates at installation. Simplicity's jet encodings and pricing stay specific to its blockchain integration. |

The [compiler](../current/lab/src/compiler.rs) expands supported extension-field products into base arithmetic, shares identical gates and removes simple identities. The [plan compiler](../current/lab/src/verifier/application/plan.rs) can reuse storage and combine single-use products with addition or subtraction. That internal rewrite is separate from [host fusion](../current/lab/src/verifier/adapters/fusion.rs), which groups neighboring Script instructions. Neither rewrite defines which verifier programs are valid.

## How much does generality cost?

**The language is generic. The arithmetic for a known block can still be specialized.** The [region evaluator](../current/lab/src/verifier/adapters/region.rs#L211-L236) uses the same Rust calls, `f.dot` or `f.bit_product`, for the forced control and a recognized block. The control supplies the host field directly. Recognition gets the field from the matching block definition.

![The forced control and a matching hybrid block use the same Rust arithmetic. A miss goes to the compiled generic plan.](figures/dispatch.svg)

Matching happens once per dictionary installation. In [Stwo 15](../current/reference/stwo-15-v2.stats) eight definitions serve 1,306 calls. The [meter records](../current/reference/meters.csv) show 1,306 native attempts in `auto`, zero in `v2` and the same 1,121,092 vector ticks in both. Stwo 21 and 70 have 1,780 and 6,631 attempts respectively. The frontend emits those templates. New formulas can miss them entirely.

We compare three paths **with host fusion off**. They share the region machinery and tasks. The `ross_region` control uses the experimental `ed` instruction to force Ross's field routines. The generic `v2` and recognizing `auto` paths run identical `ec` scripts. The control is deliberately a different encoding.

Median milliseconds for full Stwo scripts, 101 timed repetitions per case, Rust 1.95.0, virtual Apple M3 Max, macOS ARM64. Figures come from the [same post-refactor run](results/refactor.csv), column `after_p50_us`. Lower is faster.

| Stwo queries | Forced native | Generic plan | With recognition | Recognition vs forced |
|---|---:|---:|---:|---:|
| 15 | 2.388 | 2.521 | 2.442 | +2.2% |
| 21 | 3.231 | 3.420 | 3.244 | +0.4% |
| 70 | 14.071 | 14.251 | 14.110 | +0.3% |

Even with recognition disabled, the generic plan finished within 1.3–5.9% of the forced control on these three proofs. Recognition narrowed the measured gap to 0.3–2.2%. These are whole-script timings including common work. They do not measure the cost of an individual gate. The generic plan is compiled and optimized. It is separate from the deliberately simple reference.

**Did this hold on another architecture?** In the separate [archived Linux x86-64 benchmark](../current/Benchmark-v3.md#3-isolate-the-execution-effects), the corresponding differences were +2.3%, +0.5% and −0.4%. That run used the earlier code. Each percentage compares medians within its own run. The results support near-native time on these generated Stwo scripts. They provide no general bound and make no comparison to a whole-proof precompile.

**A case where the trade is expensive.** In the short WHIR Tower fold replay, forced native arithmetic took 14.625 µs. The generic plan took 27.375 µs (+87.2%). Recognition reduced that to 17.667 µs, still 20.8% above forced native. We accept a modest cost for flexibility, but this example shows why a single percentage cannot describe the design.

**What if Ross's original scripts also get fusion?** The next comparison enables host fusion on both sides. The middle column isolates what the generic plan can do before recognition. All figures are medians from the same run.

| Case | Original with fusion (`transparent`) | Generic with fusion (`v2_fused`) | Plus recognition (`v3`) |
|---|---:|---:|---:|
| Stwo 15 | 2.447 ms | 2.077 ms | 2.026 ms |
| Stwo 21 | 3.332 ms | 2.861 ms | 2.683 ms |
| Stwo 70 | 12.848 ms | 11.323 ms | 11.204 ms |
| RISC Zero receipt with native host | 16.264 ms | 16.221 ms | 16.019 ms |
| WHIR Tower fold replay | 13.959 µs | 27.375 µs | 17.625 µs |

V3 used 12.8–19.5% less time than the fused originals on the Stwo scripts. Most of that difference was already present with recognition off. The RISC Zero receipt was close. The fused original won on the WHIR Tower replay.

### Does sending the program make scripts bigger?

In these benchmarks the compiler installs the dictionary once per script. In [Stwo 15](../current/reference/stwo-15-v2.bin), 427 bytes describe eight blocks. The [region compiler recorded](../current/reference/stwo-15-v2.stats) 1,306 block calls across 157 regions. The script also keeps 206 scalar `OpFieldMul` instructions outside those regions. The WHIR Tower replay carries a 170-byte dictionary for just three calls. Reuse helps explain why the cost matters much more on short scripts.

All sizes below are bytes. V2, `auto` and V3 use the same serialized script. The proof payload is separate and unchanged.

| Case | Ross script | Hybrid script | Payload | Hybrid script + payload |
|---|---:|---:|---:|---:|
| Stwo 15 | 64,617 | 62,938 | 134,256 | 197,194 |
| Stwo 21 | 82,134 | 79,620 | 184,808 | 264,428 |
| Stwo 70 | 254,676 | 248,145 | 860,264 | 1,108,409 |
| SP1 Merkle opening | 29,057 | 33,342 | 947 | 34,289 |
| WHIR Tower fold | 109 | 289 | 16,864 | 17,153 |

The three Stwo scripts shrank by 2.6–3.1%. They are separate proof fixtures, so a query count alone cannot predict script size. The other 24 matched V3 rows grew. Several rows measure different sections of the same proof system. Recognition and fusion change zero bytes in these scripts. Any size change comes from the encoding.

### Does the transaction fit?

**All three hybrid Stwo signature scripts fit the pinned host's length limit. Only Stwo 15 also fits the block's size budget.** These are two different checks in the [pinned Kaspa snapshot](https://github.com/RossKU/rusty-kaspa/blob/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd/consensus/core/src/config/params.rs#L22-L27).

1. **Signature script.** The [transaction builder](../current/lab/src/driver.rs) prefixes the redeem script with a push instruction. This adds three bytes for Stwo 15 and five for the others. The input permits 250,000 signature script bytes.
2. **Whole transaction.** The [host mass calculator](https://github.com/RossKU/rusty-kaspa/blob/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd/consensus/core/src/mass/mod.rs#L17-L39) counts the signature script, payload and 201 more estimated bytes for this one-input, one-output transaction. Each estimated byte costs four units of transient mass. The block allows 1,000,000 units, equivalent to 250,000 estimated bytes shared by all transactions.

| Stwo queries | Signature script | Estimated transaction | Share of block size budget | Bytes left or over |
|---|---:|---:|---:|---:|
| 15 | 62,941 | 197,398 | 79.0% | 52,602 left |
| 21 | 79,625 | 264,634 | 105.9% | 14,634 over |
| 70 | 248,150 | 1,108,615 | 443.4% | 858,615 over |

![The size budget line falls between the Stwo 15 and 21 transaction estimates. The Stwo 70 payload alone stretches more than three times past the available budget.](figures/size.svg)

For **Stwo 21**, keeping the payload and transaction structure fixed would leave at most 64,988 bytes for the redeem script if it used the entire block budget. Subtract 184,808 payload bytes, 201 other transaction bytes and a three-byte push prefix from 250,000. The prefix shrinks by two bytes once the script reaches 65,535 bytes.

For **Stwo 70**, the 860,264-byte payload alone exceeds the budget. Shrinking only the script cannot make that transaction fit.

The [size test](../current/lab/src/conformance.rs) uses the archived scripts, actual payloads and pinned host parameters. It also checks dummy scripts of 64,988 and 64,989 bytes with the Stwo 21 payload. That boundary test measures size only. Producing a working verifier that small is a separate problem. These are mass estimates for the lab's transactions. Passing both size checks leaves computation, storage, other transactions, activation and network policy to consider. The benchmark uses a permissive host budget.

Peak live Rust heap is separate again. For Stwo 15 it rose from 137,336 bytes on Ross to 155,993 on V3. For Stwo 70 it fell from 517,028 to 510,497. See the [refactor comparison](refactor.md) for changes between software revisions, a different question from comparing execution strategies.

## Where the independence ends

The protocol would standardize a language and its prices. A new proof system could then supply a new script **if** its operations, data movement and host requirements fit the language and the resulting transaction fits the limits. No proof-system name or vendor ID appears in a block. Verifier authors still own their proof format, transcript, parameters, compiler and correctness.

The current frontend targets the same templates the recognizer checks. Its hit rate cannot predict how often independently written programs will match. The native templates specialize three moduli. The lab still relies on Kaspa opcodes for surrounding work. A new hash, wider arithmetic or cheaper consensus charge could need new rules. The separate RISC Zero benchmark keeps a native host and exercises just the constraint polynomial in Script. It is a timing experiment with historical fixtures. SP1 and leanVM cover sections. WHIR script timings cover captured folds. The Open Magnetar binary graph is a separate adapter. The binary-field experiments do not establish coverage by this modular block language.

The next meaningful test is an independently written verifier using the frozen language, with recognition disabled and all work priced. Until then, genericity is a property of the arithmetic interface. End-to-end portability and consensus readiness remain open.

## Reproduce

Run `bash scripts/benchmark.sh conformance` from the repository root. Look for `hybrid_arithmetic_examples_contract` and `hybrid_buffer_examples_contract`. These check the examples against the scalar reference and the other hybrid modes. The `stwo_opcode_contract` test parses both encodings of each Stwo fixture and checks the native attempts, vector calls and indexed reads. The `stwo_transaction_size_contract` test checks the signature script length and estimated transaction size against the host snapshot. See [the lab instructions](../README.md#run-the-checks) to reproduce performance measurements.
