# Verifier lab

The verifier decides whether a script succeeds and how much work it consumes under fixed rules.

## Language

**Block**

An arithmetic program with a modulus, input widths, state, gates and outputs. Here a block refers to arithmetic, distinct from a block of transactions.

**Dictionary**

An ordered list of **blocks** available during a single script. An identifier selects a block by its position.

**Region**

A sequence of operations that reads stack values and the transaction payload, then exports a new stack suffix.

**Plan**

An execution strategy for a **block**. A plan can reuse registers without changing the number of virtual registers charged.

**Fusion**

Executing a group of adjacent instructions together while preserving every observable effect of the individual instructions.

**Recognition**

Matching a complete **block** description to a supported field operation. A match permits an execution attempt. A miss leaves the original calculation intact.

**Vector tick**

A unit charged for a vector operation or an indexed read. Host script units are accounted for separately.

**Plan guard**

The cumulative bound on dictionary bytes, region bytes and virtual register visits. The guard survives script boundaries within one execution.

**Reference execution**

The interpretation that specifies the required result, first error, outputs and charges for a given input and budget.
