#!/usr/bin/env bash
# Optional reproduction of the added exports, after running all.sh.
set -euo pipefail
cd "$(dirname "$0")"
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.95.0}
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_DEBUG=0
unset STWO_WITHOUT STWO_DEBUG KASPA_NO_WORD
bash lab/sources.sh
python3 lab/lean.py
export EXTRA=$PWD/lab/fixtures LEANVM_VALUES=$PWD/pqhf/bench/leanvm/results/rate4/leanvm-values.json
(cd rk && cargo test --release --locked -p kaspa-txscript --test lean_export leanvm_field -- --exact)
python3 lab/binary.py
(cd lab/fixtures && sha256sum --quiet -c ../fixtures.sha256)
