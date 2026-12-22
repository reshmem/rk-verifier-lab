# What decides a verifier result

For the same transaction under the same rules and budgets, every path owes the [reference result](../current/REFERENCE.md). The lab has both complex execution rules and a requirement to audit the first failure. We use domain modeling for those rules. Execution is synchronous and in memory. There is no event stream, persistent repository, or separate read database.

## Responsibilities and context map

The lab maintains one [verifier language](../GLOSSARY.md). Kaspa, proof producers and the measurement harness are separate contexts at its boundaries. Ownership below refers to code responsibilities.

| Capability | Kind | Owner | Invariant |
|---|---|---|---|
| Interpret blocks, validate shapes and charge work | Core | Verifier | Check bounds before arithmetic and preserve the order of charges and errors |
| Choose a strategy and install a dictionary | Supporting | Verifier | Each evaluator keeps its own script-local dictionary. Activation belongs to the supplied host context |
| Translate proof operations and build scripts | Supporting | Compiler | Script bytes and proof payload stay distinct |
| Parse transactions and run opcodes | External | Kaspa | Host stack, script units and activation rules apply |
| Compare executions and report results | Generic | Harness | Test data and timings never determine validity |

```text
Proof producers ──▶ compiler ──▶ dictionary and script ──▶ Kaspa
                                                          │
                                             activated opcodes
                                                          ▼
                         verifier rules ◀────── Rust adapter
                                 │                        │
                         result and charges ──────────────┘
                                                          ▼
                                   harness ◀──── host result and counters
```

| Upstream → downstream | Relationship and contract owner | Translation, failures and compatibility |
|---|---|---|
| Proof producers → compiler | Supplier adapters for each proof format | Convert pinned inputs to program descriptions. An unsupported source fails fixture generation. |
| Compiler → verifier | Published language owned by the verifier | V1 and V2 use distinct dictionaries. V3 runs V2 bytes. Reject malformed input in the specified order. |
| Kaspa ↔ verifier | Host adapter with a shared set of stack and error types owned by Kaspa | The host supplies the script context, stack and payload. The adapter maps charge failures to exact host errors. Inactive rules retain reserved opcodes. |
| Compiler → harness | Published fixtures owned by the compiler | Compare regenerated scripts and traces against the archived bytes. |
| Kaspa and verifier → harness | Read-only observations owned by the harness | Compare the same bytes and budgets. Investigate mismatches before changing any fingerprint. |

The compiler and recognizer use the same template generator. The independent polynomial checks address that coupling. The scalar evaluator has its own decoder, arithmetic and pricing. A failed fused attempt resumes ordinary parsing. A failed native call uses the already charged bytecode path. An incorrect native success remains a proof obligation.

Changes to the pinned host must pass the assembly check and host tests. A new encoding, activation rule or price needs explicit versioning and separate review. See the [boundary decision](adr/0001-verifier-execution.md) and [proof gaps](../current/REFERENCE.md#what-a-proof-still-has-to-show).
