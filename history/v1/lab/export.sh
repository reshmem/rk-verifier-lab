set -eu
export FIXTURES=$PWD/lab/fixtures R0_DUMP=$PWD/pqhf/bench/risc0/results/r0_dump.json
cd rk
cp ../pqhf/bench/risc0/kaspa/risc0_parts.rs crypto/txscript/tests/
python3 ../lab/export.py
cargo test --locked --release -p kaspa-txscript --test risc0_parts export_sections -- --nocapture
export STWO_OPS3=1 STWO_VECTOR=1 STWO_V2=1 STWO_V3=1
for k in 0 2; do
unset STWO_WITHOUT
if [ "$k" = 2 ]; then export STWO_WITHOUT=gather; fi
for f in circuit_proof_b7_q15_sc4d8a7a0 qm31_proof_b7_q21 recursion_proof_b1_q70; do
n=${f##*_q}; n=${n%%_*}
ONETX_KS=$n STWO_PROOF_JSON=test-data/stwo/$f.json EXPORT_FILE=$FIXTURES/stwo-$n-$k cargo test --locked --release -p kaspa-txscript --test stwo_cairo_verifier onetx_measure -- --exact --nocapture
done
done
