set -eu
export RAYON_NUM_THREADS=1
root=$PWD
out=$root/lab/results
mkdir -p "$out"
if [ ! -f om/.patched ]; then
 mkdir -p om
 tar xzf vendor/open-magnetar.tar.gz -C om --strip-components=1
 cp -r magnetar/bench om/
 cd om
 echo 'pub mod adapter;' >>crates/om-sumcheck/src/lib.rs
 sed -i 's/^pub fn interpolate_eval(ys: \&\[K\], r: K) -> K {$/pub fn interpolate_eval(ys: \&[K], r: K) -> K {crate::adapter::evaluate(ys,r)}\npub(crate) fn original(ys: \&[K], r: K) -> K {/' crates/om-sumcheck/src/sumcheck.rs
 printf '\nom-sumcheck = {path="../om-sumcheck"}\n[features]\ncount=[]\n[[bin]]\nname="bench"\npath="src/bench.rs"\n' >>crates/om/Cargo.toml
 sed -i '/^name = "om"$/,+3{ /^dependencies = \[$/a\ "om-sumcheck",
 }' Cargo.lock
 touch .patched
else cd om; fi
cp ../magnetar/adapter.rs crates/om-sumcheck/src/
cp ../lab/src/memory.rs ../magnetar/bench.rs crates/om/src/
pin=()
if [ -n "${CPU:-}" ];then pin=(taskset -c "$CPU");fi
cargo build --locked --release -p om --bin bench
REPS=${N:-101} "${pin[@]}" target/release/bench >"$out/om-time.csv"
cargo build --locked --release -p om --bin bench --features count
REPS=3 "${pin[@]}" target/release/bench >"$out/om-mem.csv"
cp bench/*.dag "$out/"
cp bench/*.trace "$out/"
