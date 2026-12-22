# Implementing the proposed Kaspa Script extension

**Target scope.** Port the [nine instructions](../README.md#1-which-opcodes-would-we-add) needed to execute the three archived hybrid Stwo scripts on top of [Rusty Kaspa v2.3.0](https://github.com/kaspanet/rusty-kaspa/tree/v2.3.0). The byte values are provisional. The proposal keeps the existing transaction and pay-to-script-hash formats. It makes no change to the status of any existing opcode.

The lab already executes those scripts on a [modified research fork](../current/README.md#source-and-license-notes). [The run script](../current/run.sh#L10-L16) prepares that fork with two measurement patches. The [installer](../current/lab/engine.py) then applies [host.patch](../current/lab/host.patch). This patch expects the field and hash code to exist, adds historical experiments and declares a benchmark feature. **It cannot be applied directly to the release as an activation patch.**

[Read the hardcoded and hybrid scripts side by side](scripts/README.md) to see exactly which input bytes, arithmetic and hash checks the following port must reproduce.

## 1. Build the authoring tools outside Kaspa

A verifier author starts with the rules for checking a proof, including which public inputs the proof must bind. The author fixes a byte layout for the payload. The application must encode the same layout when it submits the proof.

1. **Encode arithmetic.** Emit the modulus, widths, constants, gates and output indices for each repeated calculation. Deduplicate definitions and assign script-local indices. The [Rust generator](../current/lab/src/compiler.rs) produces the lab's supported field products. A general builder needs a checked way to supply other gate sequences.
2. **Encode data movement.** Specify payload offsets, stack inputs, indexed reads, block calls and output buffers. The [region encoder](../current/lab/src/regions.rs) shows how the lab assembles these bytes. Its current translation and replay checks depend on the experimental host. Extract a standalone encoder and return clear build errors for unsupported programs.
3. **Assemble the redeem script.** Use [Kaspa's existing ScriptBuilder](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/script_builder.rs#L101-L117) to emit opcodes and [push exact data bytes](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/script_builder.rs#L208-L228). Include the surrounding hash, field and final assertion instructions. Bind the script hash in the funding output. Changing the verifier changes the commitment.
4. **Prepare the spend.** Generate the proof using the chosen proof system. Put the proof and public inputs into the specified payload layout and push the redeem script in the spending input. Estimate the full transaction size, set a sufficient compute budget and replay it locally. The lab test harness overrides the host budget during execution. A production transaction must pay for the actual work.

An encoder is enough to produce these bytes. A compiler from a higher-level language is a convenience. The [typed Stwo frontend](../current/lab/src/regions.rs#L307-L339) consumes annotated operations and prebuilt host fragments. It preserves the existing verifier schedule. Supporting an unfamiliar proof format still requires an author to implement and test its verifier.

## 2. Implement the Rust interpreter inside Kaspa

The following paths refer to the proposed integration in `kaspanet/rusty-kaspa`. Links to this repository show the prototype to adapt.

### Register the instructions

In [crypto/txscript/src/opcodes/mod.rs](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/opcodes/mod.rs#L1508-L1526), assign the agreed bytes and gate their behavior on the active rules. Keep pre-activation parsing, inactive branches and errors compatible. Add each mnemonic to the script tools and test encoding and decoding.

- Port the two [hash handlers](https://github.com/RossKU/rusty-kaspa/blob/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd/crypto/txscript/src/opcodes/mod.rs#L1679-L1749). Specify digest width, hash selection, step limits, prefix encoding and sibling order. Price each step.
- Port the [field definition and scalar operations](https://github.com/RossKU/rusty-kaspa/blob/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd/crypto/txscript/src/field.rs#L70-L124). Specify supported field encodings, operand widths and errors, including a missing inverse. The lab fork uses `blake2` and `num-bigint` in [its crate manifest](https://github.com/RossKU/rusty-kaspa/blob/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd/crypto/txscript/Cargo.toml#L26-L28).
- Add the two [hybrid handlers](../current/lab/src/verifier/adapters/kaspa.rs#L90-L146). `OpDefinePlans` takes a list of arithmetic programs (the dictionary) from the stack, validates it and installs the definitions. `OpRegion` pops region bytes, reads the transaction payload and the stack, evaluates the region and replaces the declared stack suffix with checked exports.

For the proposed scope, leave the historical V1 instructions, the forced native benchmark instruction and the mode selector in the lab. Dot and selected product can remain internal Rust routines. Neither requires a public opcode.

### Own the state and enforce the limits

Extend [TxScriptEngine](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/lib.rs#L123-L153) with a script-local field and arithmetic dictionary. Reset them at the [script boundary](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/lib.rs#L622-L663). Keep cumulative charges across scripts within one input execution.

Start with the [independent interpreter](../current/lab/src/verifier/adapters/reference.rs) and [domain limits](../current/lab/src/verifier/domain/block.rs). Check dimensions before allocation, gate references before evaluation and buffer availability before access. Preserve the [order of errors and charges](../current/REFERENCE.md#failure-and-charging-order). A validator can do this without compiling a native program.

### Set prices and activate the rules

The [runtime resource meter](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/runtime_resource_meter.rs#L7-L38) already tracks the committed script budget. Define deterministic charges for decoding, field setup, arithmetic, hash steps, buffer reads and writes, and failed operations. Derive prices from the specified operands and program, independent of environment variables, CPU features or the native routine selected. Bound live working memory. The [experimental counters](../current/lab/src/verifier/domain/meter.rs) and [plan guard](../current/REFERENCE.md#failure-and-charging-order) provide test cases. They do not constitute a complete price schedule.

Pass the approved activation rule from [transaction validation](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/consensus/src/processes/transaction_validator/tx_validation_in_utxo_context.rs#L163-L208) into the [engine context](https://github.com/kaspanet/rusty-kaspa/blob/v2.3.0/crypto/txscript/src/engine_context.rs#L10-L21). Apply it consistently in sequential and parallel validation, during replay and in mempool checks. Replace the lab's explicit `with_verifier_lab()` test switch. A script, a local configuration flag or a CPU feature cannot activate new consensus rules.

## 3. Check one spend from bytes to verdict

Run `bash scripts/benchmark.sh conformance` from the repository root. The [payload_verifier_contract test](../current/lab/src/conformance.rs#L774-L823) builds this 46-byte redeem script with the [lab's small assembler](../current/lab/src/conformance.rs#L215-L225). The [simulated previous output](../current/lab/src/driver.rs#L33-L56) commits to the script hash. The spending transaction supplies the input value. This test has no signature or recipient check. Anyone who knows the script can supply the public value 4.

```text
c4 54 9d                                               require a four-byte payload
11 ff ff ff 7f 02 01 01 01 00 02 02 04 05 00 03 06 07  push the 17-byte dictionary
eb                                                     OpDefinePlans
04 07 00 00 00                                         push the constant 7
0b 01 01 01 00 04 10 00 80 01 01 01                   push the 11-byte region
ec                                                     OpRegion
04 1c 00 00 00 87                                      push 28 and run OpEqual
```

The payload must encode one unsigned four-byte little-endian integer below 2,147,483,647. For `04 00 00 00` the region reads 4, multiplies it by the stack value 7 and exports `1c 00 00 00`. The existing equality instruction checks those four bytes. The two hybrid instructions suffice for this example. The larger Stwo scripts also use all seven field and hash instructions.

The lab tracks arithmetic work in [vector ticks](../current/REFERENCE.md#failure-and-charging-order) separately from Kaspa’s script units. The call costs 32 fixed ticks plus 8 for the two four-byte inputs and 1 for the multiplication. It costs the same on every execution path.

The order of checks matters. Three or five payload bytes fail the length check before any arithmetic charge. The four bytes `03 00 00 80` encode 2,147,483,651. Reducing that number modulo 2,147,483,647 would give 4 and allow the spend. The interpreter must charge the 41 vector ticks for the call, reject the out-of-range input and export nothing. The [test](../current/lab/src/conformance.rs#L791-L817) checks the exact error and charge across all six execution modes.

## 4. Qualify the implementation before deployment

1. Freeze encoding rules, costs, limits, activation behavior and first-error semantics. Review verifier soundness independently of interpreter determinism.
2. Publish valid and invalid vectors and run them on independent supported machines. Compare output, state, failures and charges at every budget boundary. A single mismatch blocks that candidate.
3. Keep [compiled plans](../current/lab/src/verifier/application/plan.rs), [jet recognition](../current/lab/src/verifier/adapters/recognition.rs) and [fusion](../current/lab/src/verifier/adapters/fusion.rs) optional. Prove each enabled optimization equivalent to the reference. A successful native call can still return incorrect bytes. Test agreement alone cannot prove equivalence.
4. Measure costs on the generic path and check transaction and block limits. The [size test](hybrid.md#does-the-transaction-fit) already rules out a single transaction for the two larger Stwo fixtures under the pinned limits. Changing the opcode set alone cannot make them fit.
