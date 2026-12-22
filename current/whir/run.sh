set -euo pipefail
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.95.0}
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_DEBUG=0 RUST_LOG=off
unset KASPA_NO_WORD
pin=()
if [ -n "${CPU:-}" ];then pin=(taskset -c "$CPU");fi
mkdir -p whir/results whir/build
if [ ! -e whir/build/.ready ];then
 tar xzf vendor/p3-whir-0.7.0.crate -C whir/build --strip-components=1
 cp lab/src/memory.rs whir/build/examples/
 cp whir/Cargo.lock whir/build/
 (cd whir/build && python3 ../port.py && touch .ready)
fi
(
 cd whir/build
 for kind in native native-mem;do
 flags=()
 n=${N:-101}
 if [ "$kind" = native-mem ];then flags=(--features count);n=3;fi
 cargo build --locked --release --example whir "${flags[@]}"
 REPS=$n "${pin[@]}" target/release/examples/whir -d 16 -k 4 -p 8
 cmp proof.postcard ../proof.postcard
 cmp folds.txt ../folds.txt
 cp timing.csv "../results/$kind.csv"
 done
)
python3 whir/export.py
bash whir/replay.sh
python3 whir/merge.py
