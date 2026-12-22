#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.95.0}
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_DEBUG=0 CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-7}
unset KASPA_NO_WORD STWO_DEBUG FIELD_PROFILE
# Apply the vendor patches inside rk even when invoked from a Git checkout.
export GIT_CEILING_DIRECTORIES="$PWD"
(cd vendor && sha256sum -c SHA256SUMS)
if [[ ! -f .ready ]]; then
 mkdir rk pqhf
 tar xzf vendor/rk.tar.gz -C rk --strip-components=1
 tar xzf vendor/pq.tar.gz -C pqhf --strip-components=1
 (cd rk && git apply ../pqhf/bench/stwo/patches/ops3-measurement.patch && git apply ../pqhf/bench/stwo/patches/field-parts.patch)
 touch .ready
fi
(cd lab/fixtures && sha256sum --quiet -c ../original.sha256 && sha256sum --quiet -c ../fixtures.sha256)
(cd magnetar/bench && sha256sum --quiet -c ../proofs.sha256)
bash lab/bench.sh
if [[ ${1:-} == conformance ]]; then exit 0; fi
bash lab/measure.sh
unset CARGO_TARGET_DIR
bash magnetar/run.sh
python3 lab/summary.py
