# Separate verifier rules from execution choices

The verifier lab embeds Rust in the pinned Kaspa interpreter. We keep the public entry points and place the arithmetic limits and resource rules in a domain module. Rust adapters translate Kaspa operations and errors. The build only installs that code.

The independent scalar interpreter deliberately repeats decoding, shape validation and pricing. Sharing these algorithms with the experimental evaluator would let one mistake pass both sides of a differential test. They share the block representation, meter state, guard and host data types. The benchmark can select a strategy and observe the result. It cannot change which lab opcodes are active.

The script owns its dictionaries. The execution owns the counters. Replacing a dictionary requires a successful decode, while charges already incurred survive failure. Mixing those lifetimes would change later budget decisions.

Only the benchmark API can switch modes between instructions. In that case, each evaluator retains its last successful dictionary. Ordinary regions prefer the scalar dictionary when both exist. The control opcode uses the compiled dictionary. This preserves the original single-opcode API.
