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
 printf '\nom-sumcheck = {path="../om-sumcheck"}\n[features]\ncount=[]\n[[bin]]\nname="bench"\npath="src/bench.rs"\n' >>crates/om/Cargo.toml
 python3 - <<'PYTHON'
from pathlib import Path

def replace_once(path, old, new):
    p = Path(path)
    src = p.read_text()
    if src.count(old) != 1:
        raise SystemExit(f"Unexpected pinned source in {p}")
    p.write_text(src.replace(old, new))

definition = "pub fn interpolate_eval(ys: &[K], r: K) -> K {"
replace_once("crates/om-sumcheck/src/sumcheck.rs", definition,
             definition + "crate::adapter::evaluate(ys,r)}\n"
             "pub(crate) fn original(ys: &[K], r: K) -> K {")
package = 'name = "om"\nversion = "0.1.0"\ndependencies = [\n'
replace_once("Cargo.lock", package, package + ' "om-sumcheck",\n')
PYTHON
 touch .patched
else cd om; fi
cp ../magnetar/adapter.rs crates/om-sumcheck/src/
cp ../lab/src/memory.rs ../magnetar/bench.rs crates/om/src/
set --
if [ -n "${CPU:-}" ]; then set -- taskset -c "$CPU"; fi
cargo build --locked --release -p om --bin bench
REPS=${N:-101} "$@" target/release/bench >"$out/om-time.csv"
cargo build --locked --release -p om --bin bench --features count
REPS=3 "$@" target/release/bench >"$out/om-mem.csv"
cp bench/*.dag "$out/"
cp bench/*.trace "$out/"
