set -eu
export EXTRA=$PWD/lab/fixtures SP1_DUMP=$PWD/pqhf/bench/sp1/results/sp1_dump.json
cd rk
python3 ../lab/sources.py
cargo test --locked --release -p kaspa-txscript --test sp1_export export_sp1 -- --exact --nocapture
export STWO_OPS3=1 STWO_VECTOR=1 STWO_V2=1 STWO_V3=1
for f in circuit_proof_b7_q15_sc4d8a7a0 qm31_proof_b7_q21 recursion_proof_b1_q70; do
n=${f##*_q}; n=${n%%_*}
ONETX_KS=$n STWO_PROOF_JSON=test-data/stwo/$f.json DIRECT=$EXTRA/stwo-$n cargo test --locked --release -p kaspa-txscript --test source_stwo onetx_measure -- --exact --nocapture
done
