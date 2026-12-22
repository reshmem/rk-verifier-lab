set -eu
export FIXTURES=$PWD/whir/fixtures RESULTS=$PWD/whir/results
mkdir -p "$RESULTS"
# The common test runs a receipt warm-up batch. Only whir-* rows are used here.
for ext in bin dat;do
 cp lab/fixtures/r0-Tower-poly-0.$ext "$FIXTURES/r0-Tower-poly-0.$ext"
done
cp lab/fixtures/r0-Tower-poly-0.tamper "$FIXTURES/"
set --
if [ -n "${CPU:-}" ]; then set -- taskset -c "$CPU"; fi
cd rk
for mode in time mem;do
n=${N:-101};if [ "$mode" = mem ];then n=3;fi
REPS=$n "$@" cargo test --release --locked -p kaspa-txscript --features lab-bench --test hybrid_$mode run -- --exact --nocapture --test-threads=1
done
