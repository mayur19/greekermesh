#!/usr/bin/env bash
# Remove runtime state and generated data. Leaves source files alone.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/stop.sh >/dev/null 2>&1 || true
rm -rf data
echo "generated data removed; run gm gen all to recreate"
