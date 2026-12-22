set -eu
export FIXTURES=$PWD/lab/fixtures RESULTS=$PWD/lab/results
mkdir -p "$RESULTS"
cd rk
python3 ../lab/engine.py
t=crypto/txscript/tests
mkdir -p "$t/hybrid"
cp ../lab/src/{compiler,memory,driver,conformance,receipt,regions}.rs "$t/hybrid/"
echo '#![cfg(feature = "lab-bench")]
mod memory {pub fn begin()->usize{0} pub fn end(_:usize)->(usize,usize){(0,0)}} const FILE:&str="times";include!("hybrid/driver.rs");' > "$t/hybrid_time.rs"
echo '#![cfg(feature = "lab-bench")]
#[path="hybrid/memory.rs"]mod memory; const FILE:&str="alloc";include!("hybrid/driver.rs");' > "$t/hybrid_mem.rs"
# Keep the pinned host's disabled-opcode tests and its original error expectations.
cargo test --release --locked -p kaspa-txscript --lib -- --test-threads=1
cargo test --release --locked -p kaspa-txscript --features lab-bench --test hybrid_time --test hybrid_mem --no-run
cargo test --release --locked -p kaspa-txscript --features lab-bench --test hybrid_time contract -- --test-threads=1 --nocapture
