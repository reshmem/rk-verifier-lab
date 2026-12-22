# What should a blockchain make cheap for proof verification?

**Architecture research note · 21 December 2026**  
Scope — synchronous verification by every validating node. The first eight sections are independent of any particular host chain. Section 9 returns to Kaspa.

## 1. Decision

Before choosing opcodes, choose what the chain promises to keep working. My proposed promise is that a new verifier can ship as a versioned program with no node upgrade whenever its resource use fits the existing budget. A second, stronger promise would guarantee that future verifiers remain affordable. No fixed instruction set can offer that guarantee for arbitrary future workloads.

For a chain that expects the leading proof system to change, I would prototype two ways of running **the same verifier programs**.

1. **An ordinary bounded word machine** with inexpensive memory, integer multiplication with accessible high bits, bit operations, and useful hash support. Start by charging zero new ZK-specific opcodes to this design.
2. **That machine plus modular arithmetic over resident values.** Compare both individual register instructions and a bounded, straight-line arithmetic block. Let a compiler express extension fields, polynomial identities and protocol-specific rounds. Demand evidence before making any of them permanent native interfaces.

Run a third candidate, vector operations over buffers, against both. If spending is dominated by group multiplication, a hash permutation or proof bytes, neither arithmetic design necessarily fixes the issue. Include a fixed outer proof as an alternative if the system can afford another proving step.

The most important unanswered question is **how much of the cost remains when the verifier stops paying for moving and reinterpreting intermediate data**. A large speedup from a new opcode can reflect an expensive calling convention, better algorithms, a change of pricing, or all three.

### Four meanings of minimal

| Objective | What it measures | How it can mislead |
|---|---|---|
| Fewest opcode numbers | Encoding space | One interpreter behind a single tag can be the largest design. |
| Fewest semantic obligations | Rules every independent implementation must agree on, including rejection and metering | Easy rules can make programs too long. |
| Lowest total cost today | Proof bytes, program bytes, compute, memory and proving cost | A fast path for one current system can become dead weight. |
| Lowest cost of adopting a new system | Need for a fork, client changes, new assumptions, toolchain changes and data migration | A programmable but expensive fallback can still be unusable. |

I prioritize the second and fourth objectives subject to hard resource limits. This is an architectural preference. A chain dedicated to one settlement protocol may reasonably choose a fixed verifier instead.

## 2. Derive the workload from the acceptance predicate

A direct verifier is a bounded decision procedure over a statement, a verifier configuration, proof data and sometimes auxiliary witness data. Its host must enforce the consequences of acceptance. Start with these tasks before assigning them to instructions.

| Task | Actual work | What changes between protocols |
|---|---|---|
| Identify the statement | Load authenticated program or verification key, domain, public data, old state, authorized effect | Context, version, public-input schema |
| Decode | Length checks, element and point encodings, slicing, indexing, consistency of repeated values | Layout, endianness, canonical form, variable lengths |
| Derive challenges when applicable | Absorb messages in order, hash or permute state, map outputs to indices or field elements | Hash, sponge rate, domain separation, sampling rules |
| Evaluate relations | Scalar and extension arithmetic, products, identities, small recurrences, conditional selections | Field, degree, basis, circuit, arity |
| Check commitments | Authenticate openings or combine group elements and check equations | Merkle tree, inner-product argument, polynomial commitment, other scheme |
| Finish | Enforce final equality, check public outputs, enforce the specified parser policy, accept or reject | Claim format, aggregation rules, state transition |

The transcript is often a **serial dependency**. A later challenge can depend on an earlier proof message. Many evaluations within one round can run together. Batching across a challenge boundary is legal only when the original dependencies are preserved. The [CFRG Fiat–Shamir draft](https://datatracker.ietf.org/doc/html/draft-irtf-cfrg-fiat-shamir-01) makes a useful distinction between a sponge and codecs. A permutation opcode alone does not specify a transcript.

An important counterexample to a universal pipeline is a basic Groth16 verifier. It can check a supplied proof with a public-input linear combination in a group and a pairing-product equation. It needs neither a FRI query loop nor a runtime challenge transcript for that ordinary single-proof check. [EIP-196](https://eips.ethereum.org/EIPS/eip-196) and [EIP-197](https://eips.ethereum.org/EIPS/eip-197) expose the group operations and the final relation separately.

### The workload changes even if the application stays fixed

| Workload | Computation to look for | What an arithmetic-only benchmark misses |
|---|---|---|
| Univariate FRI, including STARK applications | Evaluation, combination of openings, index-dependent fold, domain arithmetic | Transcript, authentication, proof layout and shared paths. See [Plonky3 verifier](https://github.com/Plonky3/Plonky3/blob/main/fri/src/verifier.rs). |
| WHIR and multilinear protocols | Sumcheck, multilinear evaluation, out-of-domain claims, folded codewords | Query counts, hashing and the cost of converting proof data. See [WHIR](https://eprint.iacr.org/2024/1586). |
| Binary-field proof systems | XOR, carry-less products, reduction in a polynomial basis or tower operations | Basis conversion and representation. The [Binius64 architecture](https://github.com/binius-zk/binius64/blob/main/ARCHITECTURE.md) distinguishes word constraints from Iron Spartan's binary field. |
| Inner-product argument commitments | Scalar challenges, commitments, linear combinations of points | Group arithmetic and the size and origin of the generator set. See the [Halo2 book](https://zcash.github.io/halo2/background/pc-ipa.html). |
| Pairing-based openings | Scalar work, point operations, pairing-product equation | Group encodings, validation, curve-specific costs and any setup. See [EIP-2537](https://eips.ethereum.org/EIPS/eip-2537). |
| Recursive or folded proofs | Check a small final claim or a compressed proof of prior work | The actual outer proof may have little resemblance to the inner system. See [Nova](https://github.com/microsoft/Nova). |

A particularly good controlled comparison is Nova. Its implementation offers Pedersen with an inner-product argument as well as HyperKZG and Mercury on suitable curves. Keep the application and folding construction recognizable and change the commitment backend. The work exposed to the chain changes substantially. This is why counting product names can overstate benchmark diversity.

## 3. What other systems actually put in the machine

These examples span different cost models. A recursion VM optimizes the cost of proving the verifier. A blockchain node often optimizes direct CPU verification. Their instruction designs are evidence about useful decompositions, not comparable runtime measurements.

| Precedent | Architectural decision | Implication for a new chain |
|---|---|---|
| [Bitcoin Circle STARK prototype](https://github.com/Bitcoin-Wildlife-Sanctuary/bitcoin-circle-stark) | Builds arithmetic, Fiat–Shamir, FRI and Merkle pieces with script, hints, CAT and SHA-256 | Expressibility is a low bar. This prototype does not establish a complete spend under present Bitcoin mainnet rules. |
| [EVM modular arithmetic proposal, EIP-6690](https://eips.ethereum.org/EIPS/eip-6690) | Modulus contexts, virtual registers, load/store and modular add/sub/mul | Explicitly tackles representation and data movement. The EIP is stagnant, so treat it as a design study. |
| [Cairo Mod builtin](https://www.starknet.io/cairo-book/ch204-02-08-mod-builtin.html) | A modulus, table of values and table of offsets for modular add and multiply | An arithmetic graph can replace thousands of calls across the VM boundary. Follow the data model, while benchmarking native execution separately. |
| [Triton VM](https://triton-vm.org/spec/instructions.html) | Extension and mixed-field dot steps consume memory, update an accumulator and advance pointers. Merkle steps are separate. | A streaming step can be simpler than a general matrix format. The memory semantics are part of the optimization. |
| [Miden VM](https://docs.rs/miden-vm/latest/miden_vm/enum.Operation.html) | Base and extension Horner operations, degree-two multiplication, arity-four FRI fold | Specialization is attractive when the machine and its recursive verifier evolve together. |
| [OpenVM §5.3](https://openvm.dev/whitepaper.pdf) | A native extension for recursion with memory, control, hints and custom verifier instructions | A verifier can remain a program even when its arithmetic is highly specialized. |
| [Ethereum EIP-2537](https://eips.ethereum.org/EIPS/eip-2537) and [Solana syscalls](https://solana.com/developers/docs/core/programs/syscall-reference) | Group operations and multiscalar multiplication (MSM) | A batch can enable a different algorithm as well as saving call overhead. This is stronger evidence for a native operation than dispatch savings alone. |
| [Ethereum EIP-4844](https://eips.ethereum.org/EIPS/eip-4844) | Fixed KZG point-evaluation relation with a versioned commitment reference | A narrowly defined, heavily reused relation can justify a native interface. Versioning preserves a migration path. |
| [zkVerify](https://docs.zkverify.io/architecture/core-architecture) | Per-system verifier modules and aggregated receipts | A common receipt interface relocates verifier maintenance and introduces a settlement dependency for external consumers. |
| [Simplicity](https://blog.blockstream.com/proving-simplicity-jets-with-ai) | Formally specified operations with optimized implementations and machine-checked correspondence work | Define what the optimized implementation must agree with, including unsuccessful executions. Resource pricing remains a separate obligation. |

### Independent empirical evidence

The authors of an [EVM implementation of WHIR](https://ethresear.ch/t/on-the-gas-efficiency-of-the-whir-polynomial-commitment-scheme/21301) report roughly 1.9 million gas for a 22-variable polynomial at their 100-bit setting. In a separate 20-variable experiment with 30 bits of grinding, changing the initial code rate from one half to one sixty-fourth approximately halved gas. In another experiment the smaller folding factor increased cost roughly 1.75 times. Their estimates use a conjecture and measure the commitment component. These numbers cannot be compared directly with another chain's mass or a full zkVM.

The methodological point is substantial. A fixed ISA and a different prover configuration can move a verifier across the budget line. Compare the best admissible configurations under the same security policy and account for any additional prover work.

## 4. An independent measurement on an actual verifier program

I extracted the generated [RISC Zero recursion constraint program](https://github.com/risc0/risc0/blob/31f6d18c3aac6032f2d1730f9886af3c2724ad6d/risc0/circuit/recursion/src/poly_ext.rs) and lowered its instruction stream according to the [executor](https://github.com/risc0/risc0/blob/31f6d18c3aac6032f2d1730f9886af3c2724ad6d/risc0/zkp/src/adapter.rs) at the same revision. This is one real polynomial evaluation component. It excludes hashing, authentication, parsing, the remaining proof stages and transaction costs.

**Question.** How much of a real arithmetic program is directly expressible as a long dot product? Could a different compiler make the answer look different?

### Reproduction and accounting

Run `python3 verifier_workloads.py` with internet access or provide the downloaded `poly_ext.rs` as the first argument. The script checks the source digest. It has no third-party dependencies. The SHA-256 of the input is `297599982ed571f94936060a81525ababe37f45b6cf90c61a97ddb419296918f`.

The source contains 12,366 instructions. There are 4,680 explicit multiplications, 4,067 additions and 1,389 subtractions. The remaining instructions load or initialize values and accumulate the constraints. For a mix state (t,w), mixing challenge r, expression v, conditional c and inner state (s,u), the executor uses these updates.

- AndEqz updates (t,w) to (t + wv, wr). It occurs 1,072 times.
- AndCond updates (t,w) to (t + csw, wu). It occurs 152 times.

After expansion, 4,680 + 2 × 1,072 + 3 × 152 = **7,280 multiplications** and 4,067 + 1,389 + 1,072 + 152 = **6,680 additions or subtractions**. Each is counted as one operation at the source's abstract field level. Constant folding, base versus extension-field costs and reductions are deliberately excluded.

| Structural measurement | Result | Interpretation |
|---|---:|---|
| Arithmetic nodes | 13,960 | Baseline independent of any chain's gas price |
| Adjacent in the dependency graph, single-use product feeding an accumulator plus or minus a product | 4,310 | One multiply-accumulate instruction per match could reduce dispatch count to 9,650, down 30.9% |
| Multiplications inside exact sum-of-products trees with at least two terms | 1,981 / 7,280 | 27.2% of products |
| Same, at least eight terms | 180 / 7,280 | 2.5% of products |
| After collecting signed products through add and subtract, allowing residual terms, at least two products | 3,902 / 7,280 | 53.6% of products |
| Same relaxed rule, at least eight products | 1,659 / 7,280 | 22.8% of products |
| Peak live abstract values | 1,007 | Original order with last-use recycling and no scratch allowance |

The threshold of eight is a sensitivity probe, not a measured break-even point. The stricter pass recognizes complete addition trees whose product leaves and internal partial results are single-use. The permissive pass stops at shared nodes, collects signs, and leaves any other terms to be added separately. Neither pass requires contiguous memory or the same right-hand vector across rows. The latter requirement would narrow coverage further. Packing, sign handling and residual additions have real costs.

**What surprised me.** Changing the matching rule increased the number of products in long groups by 9.2 times. The multiply-accumulate rewrite works well even on short, irregular code. That is evidence to test an alternative compiler backend. It gives no measured CPU speedup. Dot and multiply-accumulate matches overlap and cannot be added.

There is a countervailing cost for a straight-line program. With one byte for the operation and two 16-bit operand references, an implicit-destination stream for the 13,960 arithmetic instructions takes 69,800 bytes. A fused instruction with three sources takes seven bytes. The corresponding mixed stream would take 56,870 bytes before constants, input mapping, output mapping or framing. These are illustrative encodings, not measurements of the RISC Zero proof. Reusable program storage, loops and repeated patterns matter. If a script must be carried in every spend, a compact vector instruction can win on bytes alone.

### Four controls with different arithmetic structure

The same script generates synthetic controls. It checks the fused rewrite on three seeded random assignments per graph and verifies the regrouping on the final assignment. These are scalar-field sanity checks of the rewrites. They do not execute a real proof or test extension-field implementations.

| Control | Arithmetic nodes | After local multiply-accumulate | Products in strict groups ≥ 8 |
|---|---:|---:|---:|
| 64 × 16 matrix times shared vector | 1,984 | 1,024 | 1,024 / 1,024 |
| 64 degree-15 Horner evaluations | 1,920 | 960 | 0 / 960 |
| Ten rounds of pairwise multilinear reduction from 1,024 inputs | 3,069 | 2,046 | 0 / 1,023 |
| 1,024 independent pairwise products | 1,024 | 1,024 | 0 / 1,024 |

The first two rows can represent **exactly the same 64 polynomial evaluations** at a shared point x. Horner uses 960 multiplications. Generate powers from x² through x¹⁵ once and evaluate each polynomial against that shared vector instead. This costs 974 multiplications when multiplication by one is elided, or 1,038 with a dense 16-wide implementation. The first transformation adds only 1.46% more multiplications for 64 rows. For one polynomial it adds 93.3%. With distinct, transcript-dependent points the shared-vector saving may disappear.

The third row uses l + x(r − l) for each pair. It can also be written as (1 − x)l + xr, a two-term dot product over shared weights. That changes the multiplication count and may change the number of loads. The last row calls for a pairwise map with no reduction. A machine with only a shared-vector dot instruction does not directly match that shape.

**Consequence:** benchmark alternative schedules for the same computation. A count of symbol names, a count of source-level multiplications or an experiment replacing a missing opcode in place cannot establish minimality.

## 5. A serious alternative to a growing list of batch opcodes

### The host contract

Assume the host already has bounded control flow or statically bounded expansion, checked reads and writes, comparisons, a failure operation, integer arithmetic, shifts and bitwise operations, and access to the authenticated transaction context. Give it a fixed memory budget and a way to hash a slice without concatenating it on the stack. If these capabilities are missing, count their cost. Moving them to an unnamed pre-existing layer hides the design decision.

For arbitrary finite computations a bounded Boolean circuit plus input, constants and assertion is enough in principle. NAND is a complete Boolean basis. For a maximum proof size and work bound, a deterministic verifier can be unrolled into a finite circuit with length and branch logic. This existence argument says almost nothing about what fits on a real chain. A sufficiently capable host can likewise need **zero new ZK opcodes** to express the computation.

### Three competing arithmetic backends

| Backend | Semantics to prototype | Strength | Failure mode |
|---|---|---|---|
| W — word machine | Full product or high/low multiplication, add with carry or equivalent, shifts, bitwise operations, loads and stores | Portable. New moduli and other algebra can be implemented in software. | Dispatch and multiword reductions can dominate. |
| R — resident modular values | Import bounded canonical residues, add, subtract, multiply, export. Optional fused accumulate. Reuse the same context across operations. | Irregular verifier arithmetic, round-dependent logic, alternative extension bases. | Code volume, validation of many operand references, large live sets. |
| V — vector buffers | Map pairwise operations, reduce or accumulate products, stream indexed or contiguous reads | Regular batches, shared vectors, proof layout transformations and SIMD | Short recurrences, heterogeneous operands, non-contiguous data or a different family of operations. |

For R compare a register VM with a single straight-line block invocation. A prototype block might accept a modulus, input slice, immutable program and output list. Each program record computes a new value from earlier ones using ADD, SUB or MUL. No jumps, indirect stores, external calls or transcript operations inside the block. This permits up-front work counting and gives an interpreter freedom to specialize a fixed modulus. Reject forward references and invalid lengths, and bound both total instructions and live memory. Immutable inputs and no aliasing simplify independent clients.

This block is a small additional language. Charge its parsing, memory management and code bytes. If the host can already express resident arithmetic efficiently, implementing the same effect through its regular instructions is preferable. The block only earns its place if the invocation boundary or its static validation makes a material difference.

An even smaller mathematical basis uses one operation, a × b + c modulo m. Multiplication sets c to zero, addition sets b to one, and subtraction uses the residue for −1. It is a useful reference model. An implementation that charges every addition as a multiplication may be economically poor. A single opcode with special flags can quietly reintroduce three semantics.

### Can we dispense with field definitions?

For the first experiment, use only arithmetic modulo a bounded integer m ≥ 2. Addition, subtraction and multiplication are defined even if the modulus is composite. Say exactly that. The verifier program or authenticated configuration fixes the intended modulus and parameters. Consensus need not run a primality or irreducibility test on every spend. A program that relies on field laws must use parameters for which those laws hold.

For a quadratic extension with u² = d, represent a + bu by two residues. Multiplying by c + fu gives coordinates ac + dbf and af + bc. This expansion gives the compiler a portable fallback. Benchmark it against a native extension operation before specifying a tower description language. An extension opcode can save decoding, reduction and storage even if multiplication counts look similar.

For a binary polynomial basis, coefficient addition is XOR. Multiplication is carry-less followed by polynomial reduction. Ordinary integer multiplication modulo 2ⁿ has different semantics. Benchmark bit operations, a carry-less product primitive, and an optimized binary representation separately. A modulus descriptor alone does not settle representation or price.

## 6. Alternatives that alter the boundary

### A. Native relation checks

Consider an inverse. If an untrusted witness supplies y, the verifier can enforce xy = 1 in the intended algebra. A supplied inverse is an auxiliary input. It must not become an unintended transcript message or influence the statement. Handle protocols with explicit zero-denominator cases according to their own rules.

For n nonzero elements, compute prefix products using n − 1 multiplications. Check one supplied inverse of the total with one multiplication. A backwards pass recovers the individual inverses in 2(n − 1) further multiplications. Total 3n − 2, one witness element and temporary storage. Compare this with n supplied inverses and n multiplications, and with one computed inverse plus 3(n − 1) multiplications. Byte price, temporary memory and how often results are reused determine which wins. This can be library code or a native routine.

EIP-197 uses a related design principle at a very different scale. Return whether the product of pairings is the identity. Avoid exposing the internal representation of the target group. A narrow relation with a compact output can be an excellent consensus boundary when it has demonstrated demand.

### B. A fixed outer proof

A new inner verifier can be a program proved by an existing outer system. The chain authenticates the outer verifier and commits to the intended inner program and public statement. A large class of inner innovations can then ship without new native instructions. This is one of the strongest alternatives to a general verifier VM when on-chain bandwidth is scarce.

The cost is additional proving time, operational dependencies and the security assumptions of the outer proof. Replacing the outer system itself requires an upgrade path. Measure the incremental end-to-end latency, minimum economical batch size, memory, independent prover feasibility and ability to exit if the usual prover stops. A proof of a verifier and a Merkle receipt from another chain have different trust models.

### C. Client optimizations with unchanged consensus

Clients can optimize a recognized arithmetic sequence or compile validated bytecode while preserving its results, rejection behavior and metering. This is an excellent first test. **It does not alone make an over-budget transaction valid.** If a cheaper consensus charge is needed, a new discount, version or explicit operation may still require coordinated activation. Clients must bound compilation effort and have a deterministic fallback.

The useful distinction for proof-system churn is between these three actions.

| Action | Can it be local? |
|---|---|
| Ship another verifier program within existing semantics and limits | Yes, subject to authorization by the application. |
| Make the same accepted program faster without changing its observable behavior | Yes, subject to worst-case resource bounds. |
| Change which programs are accepted, what they cost under consensus, or which verification relation an existing tag denotes | Generally requires consensus coordination. |

## 7. Design for turnover explicitly

Separate the identities of the execution environment, the verifier program, the verification parameters and the application policy. For an immutable script these can be committed together. For an upgradable application, record exactly which authority or earlier policy authorizes a change. A submitted proof cannot appoint its own verifier.

| Change in the next successful system | Portable path | When a fork might still be necessary |
|---|---|---|
| New prime within the supported width | New constants and program | Existing prices or reduction performance exceed the budget. |
| New extension degree, basis or domain | New multiplication and evaluation code | Scalar expansion or program size is unaffordable. |
| New transcript, serialization, query order or arity | New verifier and codec | Missing byte operations, memory or hash throughput. |
| New arithmetic-friendly permutation | Implement as an arithmetic program | Many rounds or large constants make execution or code size infeasible. |
| New byte-oriented hash | Portable word implementation | Throughput is dominated by compression. A stable compression function can be useful where a full transcript opcode would be restrictive. See [EIP-152](https://eips.ethereum.org/EIPS/eip-152). |
| Shift from odd-prime to binary arithmetic | Bitwise software or carry-less multiplication | Software representation dominates. A different priced kernel may be necessary. |
| Shift to a new group or commitment family | Portable group code or outer proof | Group operations, validation or pairings consume the budget. |
| Proof grows beyond the transaction byte limit | Compress or aggregate off-chain, change the application protocol | Faster arithmetic alone cannot make those bytes fit. |
| A verifier version must be retired | Follow the precommitted migration or escape policy | Funds locked without an authorized transition may need exceptional coordination. |

Bind the verification result to the intended program and parameters, domain, public input schema, relevant prior state or unique spend identifier, and authorized effects. The script or protocol must derive and compare those values from authenticated context. Two spends can have identical outputs. An outputs digest alone cannot distinguish them. Keep application-specific binding separate from the internal proof transcript unless that transcript explicitly defines it.

A general-purpose verifier program solves only one upgrade problem. An existing covenant pinned to an old program cannot automatically migrate just because the VM can execute its replacement. Conversely, a registry that lets an operator substitute an arbitrary verifier gives that operator control of the application's authorization policy. Decide this separately from the instruction set.

## 8. The experiment that could select a minimum

### Freeze the treatment variables

Publish the host operations and memory model, exact acceptance predicates, proof and key encodings, allowed security assumptions, deployment model for code, target hardware, hard limits and acceptable headroom. Define whether the goal is one proof per block, many per block, or a batch proof with many downstream users. Record bandwidth and latency for the prover as well as the validator.

Use two comparisons. First hold proof bytes, statement and verifier configuration fixed to isolate implementation effects. Then allow prover parameters and representation to vary subject to the same security and latency policy. Keep these tables separate.

### Benchmark matrix

| Test | Required variants | Decision it informs |
|---|---|---|
| One FRI application | Two hash families if supported, distinct proof shapes and shared versus unshared Merkle paths | Whether hashing, data access or algebra dominates |
| One multilinear protocol | Sumcheck rounds, terminal evaluations, small and large batches | Whether a streaming recurrence or vector reduction survives a changed protocol |
| One binary-field implementation | Software words and carry-less product, same representation and conversion accounting | Whether to add a separate binary arithmetic capability |
| One IPA verifier and one pairing-based verifier | Software, group kernels, and an outer proof where feasible | Whether group support is required by the product |
| A fixed application with two commitment backends | Identical public claim | Isolate the commitment scheme from the rest of the application |
| An unfamiliar verifier selected after the ISA is frozen | No new opcodes or price changes allowed | Test onboarding without a fork |

Hold out entire **families** and rotate which family is held out. Holding out one implementation that shares a backend with the training cases tests portability poorly. Record time to implement the verifier, new handwritten native code, conformance failures and budget use. A system that needs a fork for the holdout is evidence of a missing capability. It is not by itself a reason to add one.

### Measure in physical units first

Collect whole-transaction bytes split by program, witness, proof, key and framing. Report execution time and instructions on at least one x86-64 and one ARM64 target with feature flags recorded. Capture allocation, high-water memory, bytes copied, hash input bytes, field widths, group operations, dispatch count and time by stage. Report cold and warm runs, representative valid inputs and bounded worst-case rejection. Treat code loading, validation, data decoding and cache misses as work.

Only then propose a deterministic price schedule. Charge setup, input and output processing, computation and memory under independent limits where appropriate. Charge for the maximum authorized work of a declared shape before expensive execution. If a program requires scanning to determine its shape, cap and meter the scan too. Use checked size arithmetic, explicit output limits and defined behavior for every malformed input. Byte copying, multiplication, carries, hash blocks, and curve MSM generally require different models. Do not transplant the price of a kernel optimized for one width or processor to the entire domain.

If a component takes fraction f of execution time and is accelerated by s, its ideal total speedup is 1 / (1 − f + f/s). At f = 0.20 even eliminating that time saves at most 20% of wall time. A failing byte limit remains a separate failure. Likewise, a cheaper price without measured work reduction changes capacity accounting without increasing validator capacity.

### A precise admission test

Let S be a set of semantic capabilities, w a workload and I(w,S) the admissible complete implementations we actually searched. For resource j, let Cj be usage and Bj the declared budget including the desired reserve. Define

    fit(w,S) = min over i in I(w,S) of max over j of Cj(i) / Bj
    feasible(S) = for every required workload w, fit(w,S) ≤ 1

Take the maximum for a single implementation before the minimum. Otherwise one can quietly combine the runtime of a large script with the byte size of a slower one. Missing measurements mean unknown. Failure to find a fitting implementation is evidence about the search, not a mathematical impossibility result.

Evaluate all subsets when the candidate list is short. Three optional operations give eight subsets. Seven give 128. Retune the compiler for each subset and keep complete runnable artifacts. For a larger search use a Pareto frontier of feasible sets by consensus complexity, new assumptions, headroom and upgrade burden. Compare the incumbent with replacements, including alternative memory access and scheduling, rather than testing removal alone.

For example, suppose acceleration A alone fits, and B plus C together also fit. Removing either B or C from the second design fails, yet A alone is smaller by opcode count. Conversely, removing A, B or C individually from the union may succeed. The original leave-one-out criterion can miss both answers. Even the smallest feasible set by count may have a much larger semantic footprint.

### Evidence needed before freezing an opcode

- An exact reference function with limits, canonical encodings, output and failure behavior. State whether it is a semantic shortcut, a new data-access capability or a new cryptographic assumption.
- Independent implementations or a verified implementation, differential tests and cross-platform conformance vectors. Preserve the intended public claim and transcript at every stage.
- Cost comparisons against optimized software, a different compiler schedule, reusable buffers, and a different boundary such as one witness check.
- A full transaction meeting all limits with the stated reserve, valid and invalid tests, and results on a held-out family.
- A version and retirement plan for already deployed programs, including what happens if their normal prover disappears.

## 9. Applying the result to Kaspa

[KIP-16](https://github.com/kaspanet/kips/blob/master/kip-0016.md) uses tagged verifier dispatch. [PR 1195](https://github.com/kaspanet/rusty-kaspa/pull/1195) explores a programmable approach, and [RossKU's proposal](https://github.com/saefstroem/rusty-kaspa/pull/5) adds a set of vector and related operations. Treat the benchmark prices, code and proof configurations as distinct from deployed consensus.

### What the observed savings actually buy

I used the [committed Stwo records](https://github.com/RossKU/pqhf/blob/main/bench/stwo/results/stwo-field.txt) and [measurement procedure](https://github.com/RossKU/pqhf/blob/main/bench/stwo/RESULTS-nospeed.md). These are the author's runs. The reference is the generic implementation with all three additions using the first 10 queries of a 15-query fixture, blowup 128, query PoW 26. It uses 144,703 transaction bytes, 405,673 charged compute mass and 578,812 transient mass. This is a test of one shape. The repository did not generate a fresh proof for exactly 10 queries or time those complete runs.

| In-place replacement on the generic path | Extra charged compute | Extra transaction bytes | Remaining charge difference after subtracting bytes | Fraction attributable to bytes |
|---|---:|---:|---:|---:|
| Remove Dot | 1,994,760 | 322,560 | 1,672,200 | 16.2% |
| Remove Gather | 157,459 | 77,459 | 80,000 | 49.2% |
| Remove BitProduct | 379,640 | 141,040 | 238,600 | 37.2% |

The differences are computed from the harness's charged totals, which include a one-for-one transaction-byte term here. The remainder includes budget rounding and is not elapsed CPU time. On this fixture, nearly half of Gather's measured charged-compute benefit arises from a smaller transaction. Its effect on the separate transient limit also matters. A different compiler, buffer model or reusable program can change its value substantially.

An instructive detail is that the direct no-Dot substitution costs 2,400,433 charged compute while the separately written scalar baseline costs 1,356,353. The baseline uses fewer capabilities and is cheaper. The [field-only summary](https://github.com/RossKU/pqhf/blob/main/bench/stwo/RESULTS-field.md) deliberately chooses the cheaper alternative by part. A per-part minimum does not establish the cost of one integrated transaction.

With the optimized 31-bit implementation the no-Gather version fits this particular test at 449,632 compute and 888,648 transient. The [detailed results](https://github.com/RossKU/pqhf/blob/main/bench/stwo/RESULTS-nospeed.md) report 540,847 generic compute for the full 15 queries with the three operations, versus 396,547 with the optimized implementation. The same three operations can pass or fail depending on the performance model and fixture. The [stronger proof configurations](https://github.com/RossKU/pqhf/blob/main/stwo-opcode-tradeoffs.md) involve different assumptions, implementations and prover changes.

The [cross-system table](https://github.com/RossKU/pqhf/blob/main/opcode-generality-benchmark.md) is useful evidence that certain arithmetic patterns recur. [Its methodology](https://github.com/RossKU/pqhf/blob/main/bench/NOTES.md) explains the different coverage of each column. SP1's field-only figure covers selected phases. The [wider cost model](https://github.com/RossKU/pqhf/blob/main/opcode-additions.md) estimates 4.52 million compute for SP1 and 1.59 million for RISC Zero with the three and native hash pricing. These are modeled figures with omissions. A shared speedup across several implementations is compatible with all but one still being infeasible.

### What I would build next

1. Keep the current three-operation implementation as a benchmark competitor. Preserve its exact prices and fixed fixtures in one table. Reprice all competitors consistently using the same hardware in another.
2. Add a backend with input slices, bounded resident values, modular add/sub/mul and no native extension tower. Compile the same arithmetic graphs into it. Test mixed base and extension arithmetic explicitly. Add multiply-accumulate as an independent switch.
3. Compare a generic pairwise product and a cheap indexed read with selector-dependent products and packed Gather. Separate the cases of a selector fixed at compile time, a runtime selector and ordinary element-wise multiplication. Measure the price and byte effects of each.
4. Evaluate all eight subsets of the three proposed additions, with alternative schedules. Require complete proofs generated for the target configuration. Repeat with different field and hash families and with one verifier selected only after the candidate designs are frozen.
5. Decide how much budget a proof is allowed to consume. If no candidate leaves room for the actual spend, its public-input binding and the desired block capacity, revisit aggregation or proof layout before adding more instructions.

**Recommendation.** I would not freeze any specific list from the current evidence. My leading experiment is to compare a conventional memory-oriented machine plus modular arithmetic with a vector-buffer design and a fixed outer verifier. If modular instructions over resident values are sufficient, they give new arithmetic protocols considerable freedom. If vectors still dominate after compiler and pricing controls, the measured winning operations have a defensible case for consensus.

---

### Evidence boundaries

The independent measurements here are static instruction counts, graph rewrites and synthetic arithmetic cross-checks. The Kaspa data is a reanalysis of public logs. The WHIR results, VM instruction semantics and protocol examples are sourced to their respective authors. No validator throughput, claim about a newly established security level, or globally minimal ISA follows from these measurements. No complete proof system was implemented or timed for this note.
