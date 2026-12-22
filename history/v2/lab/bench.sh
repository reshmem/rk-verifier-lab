set -eu
export FIXTURES=$PWD/lab/fixtures RESULTS=$PWD/lab/results
mkdir -p "$RESULTS"
cd rk
python3 ../lab/engine.py
t=crypto/txscript/tests
mkdir -p "$t/hybrid"
cp ../lab/src/{compiler,memory,driver,receipt,regions}.rs "$t/hybrid/"
echo 'mod memory {pub fn begin()->usize{0} pub fn end(_:usize)->(usize,usize){(0,0)}} const FILE:&str="times";include!("hybrid/driver.rs");' > "$t/hybrid_time.rs"
echo '#[path="hybrid/memory.rs"]mod memory; const FILE:&str="alloc";include!("hybrid/driver.rs");' > "$t/hybrid_mem.rs"
cargo test --release --locked -p kaspa-txscript --test hybrid_time --test hybrid_mem --no-run
cargo test --release --locked -p kaspa-txscript --test hybrid_time contract -- --test-threads=1
