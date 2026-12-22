set -eu
export FIXTURES=$PWD/lab/fixtures RESULTS=$PWD/lab/results
mkdir -p "$RESULTS"
cd rk
set --
if [ -n "${CPU:-}" ]; then set -- taskset -c "$CPU"; fi
unset KASPA_NO_WORD
for mode in time mem;do
n=${N:-101};if [ "$mode" = mem ];then n=3;fi
REPS=$n "$@" cargo test --release --locked -p kaspa-txscript --features lab-bench --test hybrid_$mode run -- --exact --nocapture --test-threads=1
done
