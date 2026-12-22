#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.95.0}
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-7}
unset KASPA_NO_WORD STWO_DEBUG FIELD_PROFILE
(cd vendor && sha256sum -c SHA256SUMS)
if [[ ! -f .ready ]]; then
 mkdir rk pqhf
 tar xzf vendor/rk.tar.gz -C rk --strip-components=1
 tar xzf vendor/pq.tar.gz -C pqhf --strip-components=1
 (cd rk && git apply ../pqhf/bench/stwo/patches/ops3-measurement.patch && git apply ../pqhf/bench/stwo/patches/field-parts.patch)
 touch .ready
fi
if [[ "${REBUILD_FIXTURES:-0}" == 1 ]]; then
 root=$PWD
 bash pqhf/bench/risc0/prepare.sh
 (cd pqhf/bench/risc0/count && cargo run --locked --release -- "$root/rk/crypto/txscript/src/zk_precompiles/tests/data" "$root/pqhf/bench/risc0/results")
 tar -xOf vendor/rk.tar.gz --wildcards '*/crypto/txscript/tests/stwo_cairo_verifier.rs' >rk/crypto/txscript/tests/stwo_cairo_verifier.rs
 (cd rk && git apply --include=crypto/txscript/tests/stwo_cairo_verifier.rs ../pqhf/bench/stwo/patches/ops3-measurement.patch && git apply ../pqhf/bench/stwo/patches/field-parts.patch)
 bash lab/export.sh
fi
(cd lab/fixtures && sha256sum --quiet -c ../fixtures.sha256)
bash lab/bench.sh
bash lab/measure.sh
python3 lab/summary.py
python3 lab/check.py
