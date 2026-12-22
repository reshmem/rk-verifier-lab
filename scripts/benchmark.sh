#!/usr/bin/env bash
# Run a pristine copy, keeping reference measurements and tracked fixtures untouched.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-smoke}" in
  conformance|smoke) export N=1 ;;
  full) export N=101 ;;
  *) echo 'Usage: bash scripts/benchmark.sh [conformance|smoke|full]' >&2; exit 2 ;;
esac
for tool in bash python3 rustup cargo git tar sha256sum cmp; do
  command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.95.0}"
rustup run "$RUSTUP_TOOLCHAIN" rustc -V
python3 scripts/identities.py
mkdir -p runs
run=$(mktemp -d "$PWD/runs/${1:-smoke}.XXXXXXXX")
echo "Writing to $run"
python3 - "$run" <<'PY'
import shutil,sys
from pathlib import Path
def skip(directory, names):
    ignored = {"__pycache__", ".DS_Store", ".git"}
    ignored.update({"current": {"rk", "pqhf", "om", ".ready"},
                    "current/lab": {"results"}, "current/whir": {"results", "build"}}.get(str(Path(directory)), set()))
    return set(names) & ignored
shutil.copytree("current", sys.argv[1], dirs_exist_ok=True, ignore=skip)
PY
cd "$run"
export GIT_CEILING_DIRECTORIES="$run"
unset CARGO_TARGET_DIR
if [[ ${1:-smoke} == conformance ]]; then
  bash run.sh conformance 2>&1 | tee run.log
  exit 0
fi
bash all.sh 2>&1 | tee run.log
python3 ../../scripts/compare.py "$run"
echo "Results in $run/lab/results/summary.csv"
