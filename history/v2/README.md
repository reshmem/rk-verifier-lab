# Verifier laboratory

Run the same script engine with six script variants on byte-identical proof payloads. See **Benchmark-v2.md** for the results and limitations. The Rust sources are in **lab/src**. The experiment is a bench-only fork with no consensus price for the new instructions. Do not deploy it.

## Reproduce

On x86-64 Linux use Rust 1.95.0, Python 3.10+, Git, Bash, tar, sha256sum, a C toolchain, and network access to crates.io or a populated Cargo cache. From the unpacked directory run these commands.

```bash
rustup toolchain install 1.95.0 --profile minimal
bash run.sh
```

Use `CPU=2 bash run.sh` to pin execution on a Linux host that allows CPU 2. Use `N=3 GENERIC_N=3 bash run.sh` for a smoke test. The archive includes the original Rust workspace and benchmark sources, pinned as source tarballs under vendor. The script unpacks them into fresh rk and pqhf directories, applies Ross's measurement patches, checks fixture digests, builds the Rust code against the pinned Cargo.lock and runs the tests. Reference outputs remain under reference. New samples and summary.csv go to lab/results. Re-run in a fresh unpacked directory if changing the integration patch itself.

The .bin files are original redeem scripts before hybrid translation. The .dat files contain the corresponding transaction payloads. Suffix 0 selects Ross's three operations. Suffix 2 selects his non-Gather script expansion. The .tamper files identify payload mutation offsets for the RISC Zero sections. No external prover is necessary. To reconstruct those inputs from upstream in a fresh unpack, use `REBUILD_FIXTURES=1 bash run.sh` with curl and patch available. That optional path downloads the three legacy crates for the instrumented RISC Zero witness dump. The standard path already runs the receipt check and all six script variants on the supplied inputs.

## Code map

- lab/src/compiler.rs constructs a small DAG for each observed arithmetic shape, folds trivial operations, shares identical gates and expands extension products to base-field arithmetic. The frontend is specialized to these fixtures.
- lab/src/block.rs validates the dictionary and executes the vector register machine. Each gate gets an implicit destination. The state output vector feeds the next column. Rows are independent and tiled into 1, 4 or 8 lanes with a partial tail. This layout describes vector semantics without promising CPU SIMD code generation.
- lab/src/driver.rs walks the reference bytecode in the original interpreter, emits a dictionary of unique programs, checks each translated operation byte-for-byte and runs real P2SH transactions. Only shapes and field configuration guide translation. The challenge bits and operands are consumed at execution time.
- lab/src/receipt.rs runs a live RISC Zero verification with a script replacing the native constraint polynomial callback. It binds the live evaluations, globals and mixing challenge to the script payload, checks the witnessed arithmetic, and returns the checked total. The pinned verifier reads only MixState.tot. The adapter is fixture-specific.
- lab/src/memory.rs wraps the system allocator in a separate binary. No allocation counter is linked into the timing test.
- lab/engine.py installs both generations of experimental opcodes and the script-local dictionary into the original Kaspa engine. lab/export.py and lab/export.sh reconstruct the inputs. lab/summary.py aggregates raw runs.

## Iteration one bytecode

0xe4 installs a table from a stack byte string. Each record starts with a little-endian u32 modulus, followed by single bytes for flags, left width, right width, state width, number of constants and number of gates. Then come the little-endian u32 constants, the three-byte gate records and a one-byte register index per state output. Gates carry operation number (0 add, 1 subtract, 2 multiply) and two source indices. Source indices must refer to earlier registers. Register order is zero, one, current control bit, state, left inputs, right inputs, constants, then intermediate results. The state starts at zero unless explicitly initialized.

Flags by bit index are 0 for initial state supplied by the left buffer, 1 for right-row broadcast, 2 for an integer bit stream and 3 for left-row broadcast. 0xe5 consumes two buffers, optional selector and starting bit, column count, row count and dictionary index. Columns run in order with state feedback. Outputs use packed little-endian residues. Memory is fresh per invocation. Script dispatch for ordinary scalar arithmetic, inversion, hashing and other host operations remains upstream. There is no opaque native dot or extension multiplication inside a block. Branch-free arithmetic implements a selected factor as 1 + bit × (factor − 1).

The experimental format uses a restricted streaming interface instead of arbitrary EVMMAX strides. It supports at most 256 virtual registers per block and 256 entries per dictionary. The interpreter checks lengths, residue ranges, shape and local work bounds. This is research code with no aggregate gas schedule or validation for arbitrary proof-system configurations.

## Iteration two

The new compiler lives in lab/src/regions.rs and the new evaluator in lab/src/fast.rs. The generator in compiler.rs also produces a predicated form of the masked program. No cached execution plan or warmed register state is shared between transactions.

- 0xeb installs the v2 arithmetic dictionary. Its record format matches v1. Bit 2 now means that a zero selector bit preserves the old state. Inputs are validated even for skipped updates. The v2 compiler therefore removes the algebraic mux gates. On installation the interpreter fuses single-use products into add or subtract consumers. It recomputes last uses after fusion, pins state and inputs, and assigns scratch slots from a free list. One bank sized to the largest plan is reused. M31 uses a Mersenne fold and BabyBear uses reciprocal multiplication, with canonical correction and a runtime fallback for other moduli.
- 0xec consumes one encoded region. A region is an acyclic sequence of vector operations with a shared register file. It borrows payload and stack slices, moves final owned outputs, frees buffers at last use, and can extend an owned left operand in place. The compiler resolves eligible stack permutations statically. When a host operation needs the values, the interpreter exports the changed suffix of the stack. Buffer ids live within a region. The arithmetic scratch allocation survives for the script. This design does not keep arbitrary values alive through hashing or control flow.
- 0xed is an experimental control. It uses the same encoding and builds the same plans as 0xec, but executes Ross’s field.dot and field.bit_product kernels. This keeps the cost of the dictionary, register engine and indexed reads in both runs. It is a comparison tool only.

Two header bytes specify the count of replaced host entries and the count of output ids. Output ids appear at the end. The intervening instructions emit implicit result ids 0 through 127. Source ids 128 through 255 reference the original stack by depth with 128 at the top. Immediate numbers use up to three unsigned base-128 bytes with continuation bits. Each instruction byte reserves its upper two bits to mark the last use of input zero or one. Reading an expired id fails.

| Low six bits | Operands |
|---|---|
| 0 | Literal length then bytes |
| 1 | Payload offset and length |
| 2 | Input id, offset and length |
| 3 | Left and right ids to concatenate |
| 4, 5 | Source id, index vector id, element width. Use little-endian u16 or u8 indices respectively. The all-ones index emits zero bytes of the requested width |
| 16–63 | Block id plus 16. Two input ids, n, m, then a selector id and bit offset for masked calls |

The compiler accepts only the straight-line forms seen in the fixture scripts. It may fail on other scripts. It does not emit a general-purpose replacement for all Script control flow. Regions have limits on register count, temporary bytes and element size. This prototype has no aggregate consensus metering. The matched-host control never runs in the ordinary v2 path.

## Checks and data

lab/check.py checks workload metadata and paired sample ordering, then writes paired.csv. The iteration-one.csv file preserves the archived first run solely for identity checks. The published comparison uses fresh samples throughout. The reference directory contains raw timing and allocator samples for both profiles, the combined summary, paired comparisons, region statistics and the run log. Use the first row of each CSV as the schema. The live receipt repeats the Tower polynomial region statistics because that script runs inside the verifier. Do not add the standalone section times to the live time.

The compiler compares v1 with Ross at every vector site. It compares v2 and the matched control with v1 on both VM stacks at every region exit. The test harness also checks malformed inputs, mutated payloads and a wrong receipt claim. The v2 contract test exercises partial vector lanes, zero and mixed masks, out-of-range factors on inactive columns, register expiration and index bounds. None of these checks constitute a production security review.

## Source attribution

- [RossKU/rusty-kaspa at 6bdd762](https://github.com/RossKU/rusty-kaspa/tree/6bdd762ac148e4ba04244bf5fe5eee0cf24354cd) supplies the upstream Rust code, Stwo fixtures, legacy seal and opcode implementation. The original license is in vendor/Kaspa-ISC.txt and the upstream source archive.
- [RossKU/pqhf at 7d7e10a](https://github.com/RossKU/pqhf/tree/7d7e10a3f2b23bd75e4b72ae5e067be8e4a524c6) supplies the benchmark patches and fixture generation methodology, licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). See vendor/pqhf-CC-BY-4.0.txt. The included fixture exports and adapted measurement logic are derived from those materials. The arithmetic compiler, new execution blocks, adapter and paired measurements were added for this experiment.
