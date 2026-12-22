set -eu
export FIXTURES=$PWD/lab/fixtures RESULTS=$PWD/lab/results
mkdir -p "$RESULTS"
cd rk
pin=()
if [ -n "${CPU:-}" ];then pin=(taskset -c "$CPU");fi
unset KASPA_NO_WORD
for mode in time mem;do
n=${N:-101};if [ "$mode" = mem ];then n=3;fi
REPS=$n "${pin[@]}" cargo test --release --locked -p kaspa-txscript --test hybrid_$mode run -- --exact --nocapture --test-threads=1
done
