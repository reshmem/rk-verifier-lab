# Only the reference interpreter defines the lab result

The same transaction, witness, previous outputs, rules, context and budgets must produce **one** result. A single counterexample disqualifies an execution path. There is no tolerance for a different byte, a different charge or a different first error. This is a lab specification. Consensus deployment remains blocked.

## One transaction at the boundary

A script supplies 4 and 7 to a one-column dot product. Both inputs are four-byte little-endian residues. These are the bytes inside the redeem script in [the default-mode test](lab/src/conformance.rs).

```text
11 ff ff ff 7f 02 01 01 01 00 02 02 04 05 00 03 06 07 eb   install dictionary
04 04 00 00 00 04 07 00 00 00                              push 4, push 7
08 02 01 10 81 80 01 01 00 ec                              replace both by one result
```

1. With 41 vector ticks and enough host units the result is `1c 00 00 00` (28). The cost is 32 fixed ticks, 8 input bytes and 1 multiplication unit.
2. With 40 ticks the first debit fails with `InvalidState("vector budget")`. The operands stay on the stack. No vector ticks are spent.
3. The plan guard is 17 dictionary bytes plus 8 region bytes, then 8 virtual registers on successful debit. Its totals are 25 on that budget failure and 33 on success. The host charges separately.

These are all eight registers for that column. The state changes only after both gates finish.

```text
register    0     1     2      3       4      5       6          7
meaning    zero  one   bit   state   left   right   r4 × r5   r3 + r6
value       0     1     0      0       4      7      28         28
                                                               │
next state and exported word  ◀────────────────────────────────┘
```

## Which interpreter decides

The pinned Kaspa context leaves the five lab opcodes reserved. The harness calls `EngineCtx::with_verifier_lab()` before starting each transaction. This activates the lab opcodes, vector meter and dispatch hooks. Without activation an executed lab opcode returns the host's invalid-opcode error. Inactive branches skip it. No script or optimizer can select the rule context.

| Bytes | Reference | Experimental comparison |
|---|---|---|
| Original script | Pinned host, one opcode at a time. Ross is the unfused baseline. | Transparent fusion and binary kernels |
| V1, `e4/e5` | [Original block evaluator](lab/src/verifier/adapters/block.rs) with explicit selector input | Historical translation checks |
| V2, `eb/ec` | [Independent decoder and scalar interpreter](lab/src/verifier/adapters/reference.rs) | Compiled V2, V2 with fusion, recognition only, V3, direct frontend output |
| `ed` | Disabled with `InvalidState("benchmark control disabled")` | Only the matched-host experiment `ross_region` enables it |

V3 runs V2 bytes with fusion and automatic recognition. With lab rules active, the default VM builds no V2 plans. It turns off the pinned host's specialized field dispatch while retaining the descriptor's assigned price. The build integration removes the upstream measurement override `KASPA_NO_WORD`. The price table includes the pinned word eligibility rules. Changing those rules requires a separate review of prices.

Only a build with the explicit `lab-bench` feature has the mode selector. It starts in reference mode and falls back to it for unknown mode names. These experiments do not establish consensus rules for a live chain.

The public V1 call `Block::run` accepts decoded arithmetic blocks. A compiled `Plan` retains an inspection view of a block but uses physical registers and drops the V1 gates. Execute it through `Machine::run` to enforce the original visit bound. Passing the inspection view to `Block::run` returns the invalid arithmetic block error.

## Decode and execute V2

The script and each stack value are limited to 1,000,000 bytes. The pinned host checks 244 combined stack items after each opcode and counts at most 1,000,000 non-push operations per script. It checks disabled and illegal opcodes even in inactive branches. Inactive ordinary operations have no execution effects. Each script gets fresh dictionaries.

1. **Install** with `eb`. Pop the dictionary, charge its length to the guard, then parse exactly 1–256 consecutive records. Each starts with a little-endian u32 modulus from 3 through 2³¹−1. The arithmetic is modulo this integer. No primality test is implied. Six u8 values give flags, left width, right width, state width, constant count and gate count. Input widths are positive, state width is 1–16. Only the low four flag bits are allowed.
2. **Check the program.** Read the constants as little-endian u32 residues strictly below the modulus. Each gate is three bytes for operation, left and right register. Operations 0, 1 and 2 add, subtract and multiply modulo the modulus. There are at most 256 registers, ordered as zero, one, bit, state, left, right, constants and gate results. Each gate may read only earlier registers. One valid register index per state word ends the record.
3. **Read a region** with `ec`. Pop the code. Require transaction payload access and installed plans, then charge the code length to the guard. The first two bytes give the number of stack items to replace and the count of trailing output IDs. Check these counts before executing the intervening instructions. IDs 128–255 refer to the original stack by depth, with 128 at the top. IDs 0–127 refer to earlier, live region results. Operands use the [V2 instruction table](DESIGN-v2.md#iteration-two).
4. **Read immediates** as little-endian base-128 groups, with bit 7 meaning another byte follows. The encoder uses the shortest form. The archived interpreter accepts a terminated form of up to three bytes, including padding. Changing this acceptance rule would change the language. Selector values use the host's signed-magnitude little-endian integer decoder, at most eight bytes. Require a nonnegative value and no set bit at or above offset plus column count, which must be at most 63.
5. **Run rows independently.** State starts at zero. Flag 1 initializes its prefix from the left buffer and leaves the left input registers zero. The left width must then fit the state. Flags 2 and 8 repeat the right and left rows respectively. Flag 4 enables the selector. Validate every input residue before skipping a zero bit. An unmasked call supplies bit zero and always executes. Read all next-state outputs before replacing any state word. Export the final rows in order as little-endian u32 words.
6. **Commit outputs.** Last-use bits 6 and 7 expire the respective local operands after reading them. Expiring a host ID or reading an expired ID fails. Count each result and each output copy, including repeated IDs, toward the 16,000,000-byte region limit. Validate all exports before replacing the stack suffix. The host charges pushed bytes after the stack write, then checks stack height. There is no rollback of prior charges.

## Failure and charging order

Stop at the first error. Preserve the pinned host's exact typed error and arguments, including numeric decoding errors. A malformed block or region normally returns `InvalidState("invalid arithmetic block")`. The guard and invalid read dimensions use `InvalidState("invalid fused operand")`. An error in a recognized routine retries the bytecode evaluator with the existing debit. A failed fused attempt discards its tentative charges and resumes the original parser with the original operands.

| Operation | Order and bounds |
|---|---|
| V2 vector | Validate IDs, dimensions, selector and exact lengths. At most 1,000,000 row-column pairs, 1,000,000 output bytes and 32,000,000 virtual register visits per call. Debit vector ticks, add visits to the guard, then inspect residues and compute. |
| V2 indexed read | Decode width and count. Reject zero width, zero count or a result over the element limit before debit. Charge 32 + count × (width + 2). Check alignment and actual indices after debit. The all-ones index contributes one zero element. Host Gather checks alignment before charging. |
| Vector debit | For input lengths A and B, n columns and m rows, divide A by n×m and B by n, or A by m and B by n×m when masked. Round each up to whole four-byte words. Let w be the larger width. Charge 32 + A + B + n×m×w². A failed debit leaves the previous counter unchanged. For V2, a cumulative sum above u64::MAX exceeds every possible budget and gives the vector budget error. |
| Plan guard | Accumulate dictionary bytes, region bytes and virtual visits across the execution. Exactly 2³² passes. A larger total fails with the attempted total recorded. |
| Host | Preserve the pinned engine's ordered script-unit debits and signature count. A failed debit leaves previous units consumed. Costs for different wire formats can differ. No production price for all work has been adopted. |

Dimensions are bounded before products and allocation. Vector pricing uses u64 for the pair count, including when the host has not yet checked its shape. Gate inputs fit 31 bits. Multiplication and a fused addend fit u64. Byte offsets into indexed sources are computed only after checking the element index. Local resource exhaustion and timeouts are operational errors. They cannot supply a script verdict.

## What a proof still has to show

The target is universal. For every fixed input and budget, every supported CPU, build and sequence of optimization choices must produce the reference outcome. This includes malformed and underfunded transactions.

**What fixes the path today?** The [lab mode](lab/src/verifier/application/mod.rs) selects the evaluator. When recognition is enabled, the [matcher](lab/src/verifier/adapters/recognition.rs) compares the full block descriptor against the same templates on ARM64 and x86-64. CPU features play no role in that comparison. With the same version, options, mode and block bytes, a different match would be unexpected and warrants investigation. A match only leads to a native attempt after the call passes validation and charging.

**What has to hold across modes and versions?** The [test harness](lab/src/conformance.rs) runs the same transaction in different modes on purpose. A future implementation might add another equivalent routine. The reference outcome must hold even across implementations with different optimizations.

Start the reference and candidate in the same logical state. Each candidate step must advance by one or more reference instructions or terminate. Expand that step in the reference interpreter. Both must reach the same first error and state at failure, or reach the same next instruction with identical stack bytes, live values and remaining resources. Compare logical values even when the candidate stores a compiled plan. Establishing this for every step preserves equality by induction. The proof also requires a unique, terminating reference execution and a bound on every intermediate calculation.

1. **Fusion** must preserve parsing, branch activity, temporary stack heights, operation counts, operand order and the point of every charge. [The Z3 models](../scripts/proofs.py) cover nonnegative literal decoding, the successful-match domain of payload slicing including a failed output charge. The remaining opcodes, fallback and correspondence of the models to Rust need proof.
2. **Recognition** requires a complete descriptor match. [The polynomial check](../scripts/identities.py) runs the actual generator and independently expands each active gate program over formal input and state variables. Equal coefficients establish the specified one-column identity for all residues. Inactive inputs must still be checked. The native field routines, register allocation, mask loops, dispatch and byte packing need implementation-level equivalence proofs. Retrying on a native error cannot catch an incorrect successful result.
3. **Portability** requires those proofs to hold for each supported target and build. The integer models bound V2 shape products on 32-bit indices, show that the two rounding formulas agree, and compare the outcome and accumulated spend of a vector debit for every u64 limit and prior spend, including limits lowered during a test. The default limit is 2³⁶. They also bound gate intermediates and check unsigned wrapping correction and two modular reductions. These claims assume the declared input ranges. The [differential suite](lab/src/conformance.rs) compares identical transactions within a build. The [60 fingerprints](lab/conformance.sha256) compare builds. Neither establishes that all possible executions agree.

The fingerprints bind script bytes, payload bytes, ordinary-budget results, mutation offsets and results. They include exact test error text from the pinned Rust debug representation, stack bytes, region exports, host units, signature count, ticks, guard, calls and reads. Lengths and counters are u64 little-endian. The tests compare exact and one-less budgets separately. The fingerprints are regression data. Never regenerate them automatically after a mismatch.

See [the run record](CONFORMANCE.md) for the tested scope and gaps.
