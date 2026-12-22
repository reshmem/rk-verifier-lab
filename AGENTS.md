# Working on the verifier lab

The research question is how little consensus functionality a blockchain needs to support evolving proof systems. Kaspa is the current host. Read DETERMINISM.md first. The latest comparable run is current/Benchmark-v3.md. Earlier reports are historical context.

- Work in current/lab/src and the integration scripts. Generated rk, om, pqhf and whir/build directories are disposable. The Rust workspace is assembled from pinned snapshots by the shell scripts.
- Keep current/reference, history, checks and the supplied proof corpus as baselines. Write new observations separately. Keep the original scripts, fields, proofs and negative checks aligned when benchmarking.
- Run python3 scripts/verify.py before changes. For executable checks use bash scripts/benchmark.sh smoke. Compare matched variants in a single full run for performance. Report time, peak incremental live Rust heap and serialized script bytes separately from payload.
- Ross is the optimized baseline. Transparent runs identical wire bytes with fused host dispatch. V2 is the generic hybrid. V3 adds automatic recognition and host fusion. Direct is a separate Stwo source frontend. Consult the scope column before comparing variants. RISC Zero keeps a native host. SP1 and leanVM cover sections. Open Magnetar is an independent implementation. WHIR script timings cover captured folds.
- Treat deterministic consensus behavior as mandatory. The next engineering priority is a simple reference specification and differential tests for output bytes, verdicts, relevant errors and all resource limits. Preserve a path that runs with every optimization disabled.
