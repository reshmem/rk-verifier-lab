set -eu
export FIXTURES=$PWD/lab/fixtures
out=$PWD/lab/results
mkdir -p "$out/generic"
cd rk
pin=()
if [ -n "${CPU:-}" ]; then pin=(taskset -c "$CPU"); fi
unset KASPA_NO_WORD
for cfg in fast generic; do
export RESULTS=$out
n=${N:-101}
if [ "$cfg" = generic ];then export KASPA_NO_WORD=1 RESULTS=$out/generic; n=${GENERIC_N:-51}; fi
for mode in time mem; do
if [ "$mode" = mem ];then n=3;fi
REPS=$n "${pin[@]}" cargo test --release --locked -p kaspa-txscript --test hybrid_$mode run -- --exact --nocapture --test-threads=1
done
done
