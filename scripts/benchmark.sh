#!/usr/bin/env bash
# Full-scale bars and budgets. Only meaningful on the reference machine in
# benchmarks/budgets.json.
set -uo pipefail
cd "$(dirname "$0")/.."
[ -x target/release/gm ] || { echo "run scripts/build.sh first"; exit 1; }
target/release/gm gen all --profile full
target/release/gm check all --profile full
target/release/gm check selftest --profile full
target/release/gm bench --profile full
