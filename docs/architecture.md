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

## Rust boundaries

All of these files compile inside the existing `kaspa-txscript` crate. The application and domain use direct Rust calls. No new service, process or runtime dependency is involved.

```text
current/lab/
├── host.patch                 activation and host calls
├── engine.py                  installation into the pinned workspace
└── src/
    ├── verifier/
    │   ├── mod.rs             public paths for existing callers
    │   ├── domain/
    │   │   ├── mod.rs         shared limits and types
    │   │   ├── block.rs       widths, state, register and visit limits
    │   │   └── meter.rs       charges, guard and failed debits
    │   ├── application/
    │   │   ├── mod.rs         execution lifetime and selection of modes
    │   │   └── plan.rs        compile gates and assign physical registers
    │   └── adapters/
    │       ├── mod.rs         Kaspa error mapping
    │       ├── kaspa.rs       dictionary installation, region calls and Work
    │       ├── reference.rs   independent V2 interpreter
    │       ├── block.rs       V1 wire decoding and execution
    │       ├── compiled.rs    machine, scratch space and field dispatch
    │       ├── region.rs      compiled V2 execution and stack exports
    │       ├── recognition.rs exact descriptor comparisons
    │       ├── fusion.rs      grouped host instructions
    │       ├── binary.rs      binary field operations
    │       └── boundaries.rs  charge and register regression tests
    ├── compiler.rs, regions.rs    compiler and templates
    └── driver.rs, conformance.rs  benchmark and differential checks
```

| Previous representation | Current name | Why it belongs here |
|---|---|---|
| Charges inside the fusion implementation | `Meter` and `ChargeError` | A host script-unit meter cannot represent vector ticks, the plan guard or their different failure rules. The adapter translates failures to existing `TxScriptError` cases. |
| Independent switches in `Work` | `Mode` | Each benchmark label selects one supported combination. Unknown labels use the reference. The build feature gates the selector. |
| Counters mixed with public reporting flags | `Execution` | Keeps the meter, strategy and counters across scripts. `Work` remains the public snapshot. |
| Two V2 fields on the engine | `Dictionary` | Keeps the last successful installation for each evaluator during the script. V1 blocks stay separate. |
| Binary dispatch values 1 and 2 | `BinaryField` | Names the two recognized binary fields at dispatch. An absent match uses the ordinary field implementation. |
| `Block`, `Plan`, `Machine` | Existing types | A block owns its program. A plan assigns physical registers. Only the machine can execute those registers. |
| Stack, stack items, script units and opcode numbers | Existing Kaspa types and constants | One host defines stack limits, byte order at the host boundary, and script-unit prices. |

### Public usage

The [usage test](../current/lab/src/conformance.rs) calls both public paths on the same inputs. A 4 × 7 dot product returns the little-endian bytes of 28.

```rust
let blocks = decode(&dictionary)?;
let mut machine = Machine::new(&dictionary)?;
let expected = blocks[0].run(&left, &right, 1, 1, 0)?;
let actual = machine.run(0, &left, &right, 1, 1, 0)?;
assert_eq!(actual.as_slice(), expected);
```

The entry points remain `block::decode`, `Block::mask`, `Block::run`, `block::fast::Machine::{new, install, run}` and `fusion::Work`. The VM still exposes `bench_work`. Selecting a benchmark mode and setting the initial guard require `lab-bench`. There are no new public types. The last arguments specify columns, rows and selector bits. The machine also takes a block identifier first.

### Dependency check

The pinned Cargo manifest adds the empty `lab-bench` feature. It adds no crates. The [patch](../current/lab/host.patch) keeps the host entry points in the same crate.

| Module | Imports | Dependency on the host |
|---|---|---|
| Domain | Rust primitives and collections | Uses the existing `MAX_SCRIPT_ELEMENT_SIZE` constant. It has no dependency on dispatch, parsing or a concrete evaluator. |
| Application | Domain types, `std::ops::Deref` and the existing `smallvec` crate | No adapter or host engine imports. The scratch array belongs to the machine. |
| Adapters | Domain, application, existing `smallvec`, Kaspa stack, VM, field, opcodes, constants, parser, error and meter | Converts wire bytes, executes against Kaspa and translates errors. Only the recognizer calls the compiler template generator. |
| Host hooks | `Execution`, `Dictionary`, `Block` and the adapter methods | The engine owns the execution. End of script clears dictionaries and leaves the meter intact. |

The block limit of 256 entries, register limit of 256 slots and state limit of 16 words have independent meanings. Their names follow the [reference rules](../current/REFERENCE.md). The scalar implementation checks the wire limits independently so a mistaken edit to an optimized bound can be detected. The vector and guard budgets remain distinct from the host's script units.

### Rust API inventory

The signatures below omit the enclosing generic engine types. `Result<T>` uses Kaspa's `TxScriptError`. The verifier exports no new public constants, traits or service interfaces.

```rust
// block
fn decode(src: &[u8]) -> Result<Vec<Block>>
Block::mask(&self) -> bool
Block::run(&self, a: &[u8], b: &[u8], n: usize, m: usize, bits: u64) -> Result<Vec<u8>>

// block::fast
Machine::new(table: &[u8]) -> Result<Self>
Machine::install(table: &[u8], auto: bool) -> Result<Self>
Machine::run(&mut self, id: usize, a: &[u8], b: &[u8], n: usize, m: usize, bits: u64)
    -> Result<StackEntry>

// Host integration
EngineContext::with_verifier_lab(self) -> Self
TxScriptEngine::bench_work(&self) -> fusion::Work
// lab-bench only
TxScriptEngine::bench_mode(&mut self, mode: &str, limit: u64)
TxScriptEngine::bench_guard_used(&mut self, used: u64)
```

| Existing type | Public data | Meaning and constraints |
|---|---|---|
| `Block` | No public fields | Decoded gate program. A plan's block view is for inspection. |
| `Plan` | `slots`, `virtuals`, `fused` | Physical storage count, original register count and fused operations. Dereferences to `Block`. |
| `Machine` | `plans` | Compiled blocks and private scratch storage. Use `Machine::run` for execution. |
| `Work` | `used`, `limit`, `calls`, `reads`, `physical`, `hits`, `groups`, `reference`, `auto`, `fuse` | Snapshot for existing tools. The legacy name `physical` means the plan guard, which charges virtual visits. |
| `TxScriptEngine` | `region_trace` with `lab-bench` | Optional test observation of exported values. |

The caller still passes positional dimensions and selector bits in `machine.run(0, &left, &right, 1, 1, 0)`. Descriptive local variables help distinguish the arguments. A new parameter type would change the public interface. This refactor keeps those signatures. Debug formatting of internal block fields can change and is outside the wire contract.

See [the measured behavior and performance](refactor.md) for the independent review findings, regressions and open verification work.
