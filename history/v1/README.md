# Verifier laboratory

Run the same script engine with four instruction sets on byte-identical proof payloads. See **Benchmark.md** for the results and limitations. The Rust sources are in **lab/src**. The experiment is a bench-only fork with no consensus price for the new instructions. Do not deploy it.

## Reproduce

On x86-64 Linux use Rust 1.95.0, Python 3.10+, Git, Bash, tar, sha256sum, a C toolchain, and network access to crates.io or a populated Cargo cache. From the unpacked directory run these commands.

```bash
rustup toolchain install 1.95.0 --profile minimal
bash run.sh
```

Use `CPU=2 bash run.sh` to pin execution on a Linux host that allows CPU 2. Use `N=3 GENERIC_N=3 bash run.sh` for a smoke test. The archive includes the original Rust workspace and benchmark sources, pinned as source tarballs under vendor. The script unpacks them into fresh rk and pqhf directories, applies Ross's measurement patches, checks fixture digests, builds the Rust code against the pinned Cargo.lock and runs the tests. Reference outputs remain under reference. New samples and summary.csv go to lab/results. Re-run in a fresh unpacked directory if changing the integration patch itself.

The .bin files are original redeem scripts before hybrid translation. The .dat files contain the corresponding transaction payloads. Suffix 0 selects Ross's three operations. Suffix 2 selects his non-Gather script expansion. The .tamper files identify payload mutation offsets for the RISC Zero sections. No external prover is necessary. To reconstruct those inputs from upstream in a fresh unpack, use `REBUILD_FIXTURES=1 bash run.sh` with curl and patch available. That optional path downloads the three legacy crates for the instrumented RISC Zero witness dump. The standard path already runs the receipt check and all four script variants on the supplied inputs.

## Code map

- lab/src/compiler.rs constructs a small DAG for each observed arithmetic shape, folds trivial operations, shares identical gates and expands extension products to base-field arithmetic. The frontend is specialized to these fixtures.
- lab/src/block.rs validates the dictionary and executes the vector register machine. Each gate gets an implicit destination. The state output vector feeds the next column. Rows are independent and tiled into 1, 4 or 8 lanes with a partial tail. This layout describes vector semantics without promising CPU SIMD code generation.
- lab/src/driver.rs walks the reference bytecode in the original interpreter, emits a dictionary of unique programs, checks each translated operation byte-for-byte and runs real P2SH transactions. Only shapes and field configuration guide translation. The challenge bits and operands are consumed at execution time.
- lab/src/receipt.rs runs a live RISC Zero verification with a script replacing the native constraint polynomial callback. It binds the live evaluations, globals and mixing challenge to the script payload, checks the witnessed arithmetic, and returns the checked total. The pinned verifier reads only MixState.tot. The adapter is fixture-specific.
- lab/src/memory.rs wraps the system allocator in a separate binary. No allocation counter is linked into the timing test.
- lab/engine.py installs the two experimental opcodes and the script-local dictionary into the original Kaspa engine. lab/export.py and lab/export.sh reconstruct the inputs. lab/summary.py aggregates raw runs.

## Bytecode

0xe4 installs a table from a stack byte string. Each record starts with a little-endian u32 modulus, followed by single bytes for flags, left width, right width, state width, number of constants and number of gates. Then come the little-endian u32 constants, the three-byte gate records and a one-byte register index per state output. Gates carry operation number (0 add, 1 subtract, 2 multiply) and two source indices. Source indices must refer to earlier registers. Register order is zero, one, current control bit, state, left inputs, right inputs, constants, then intermediate results. The state starts at zero unless explicitly initialized.

Flags by bit index are 0 for initial state supplied by the left buffer, 1 for right-row broadcast, 2 for an integer bit stream and 3 for left-row broadcast. 0xe5 consumes two buffers, optional selector and starting bit, column count, row count and dictionary index. Columns run in order with state feedback. Outputs use packed little-endian residues. Memory is fresh per invocation. Script dispatch for ordinary scalar arithmetic, inversion, hashing and other host operations remains upstream. There is no opaque native dot or extension multiplication inside a block. Branch-free arithmetic implements a selected factor as 1 + bit × (factor − 1).

The experimental format uses a restricted streaming interface instead of arbitrary EVMMAX strides. It supports at most 256 virtual registers per block and 256 entries per dictionary. The interpreter checks lengths, residue ranges, shape and local work bounds. This is research code with no aggregate gas schedule or validation for arbitrary proof-system configurations.

## Source attribution

- [RossKU/rusty-kaspa at 6bdd762](https://github.com/RossKU/rusty-kaspa/tree/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd) supplies the upstream Rust code, Stwo fixtures, legacy seal and opcode implementation. The original license is in vendor/Kaspa-ISC.txt and the upstream source archive.
- [RossKU/pqhf at 7d7e10a](https://github.com/RossKU/pqhf/tree/7d7e10a3f2b23bd75e4b72ae5e067be8e4a524c6) supplies the benchmark patches and fixture generation methodology, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). See vendor/pqhf-CC-BY-4.0.txt. The included fixture exports and adapted measurement logic are derived from those materials. The arithmetic compiler, new execution blocks, adapter and paired measurements were added for this experiment.
