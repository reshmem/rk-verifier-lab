#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
bash run.sh
CPU=${WHIR_CPU:-${CPU:-}} bash whir/run.sh
