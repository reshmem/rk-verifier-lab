# Verifier lab

The verifier decides whether a script succeeds and how much work it consumes under fixed rules.

## Language

**Node**

A running instance of Kaspa software that validates transactions. The lab can compare execution modes within one test executable.

**Execution mode**

The harness setting that selects the scalar reference or a compiled evaluator and its optimizations. The default is the reference. Only the benchmark build exposes mode selection.

**Hybrid execution**

Kaspa Script handles the surrounding verifier. Bounded arithmetic programs express repeated calculations. The generic evaluator handles every supported block. Recognition can accelerate an exact match.

**Gate**

An operation that adds, subtracts or multiplies two earlier register values modulo the block's modulus.

**Directed acyclic graph (DAG)**

Values and operations connected by one-way dependencies with no cycles. In an arithmetic block the gates form a graph for one column. In a region the dependencies connect buffers. [See both examples](docs/hybrid.md#two-graphs-two-jobs).

**Block**

An arithmetic program with a modulus, input widths, state, gates and outputs. Here a block refers to arithmetic, distinct from a block of transactions.

**Dictionary**

An ordered list of **blocks** available during a single script. An identifier selects a block by its position.

**Region**

A sequence of operations that reads stack values and the transaction payload, then exports a new stack suffix.

**Plan**

An execution strategy for a **block**. A plan can reuse registers without changing the number of virtual registers charged.

**Jet**

A native implementation of a specified calculation. The lab uses [jet-style recognition](docs/hybrid.md#why-jets-matter). The script still contains the full calculation. A match earns no discount.

**Host fusion**

Executing a group of adjacent Script instructions together while preserving every observable effect of the individual instructions.

**Recognition**

Matching a complete **block** description to a supported field operation. With recognition enabled, the matcher uses the block bytes and fixed templates. CPU features play no role. A match permits an attempt after validation and charging. A miss runs the compiled plan.

**Vector tick**

A unit charged for a vector operation or an indexed read. Host script units are accounted for separately.

**Plan guard**

The cumulative bound on dictionary bytes, region bytes and virtual register visits. The guard survives script boundaries within one execution.

**Reference execution**

The interpretation that specifies the required result, first error, outputs and charges for a given input and budget.
