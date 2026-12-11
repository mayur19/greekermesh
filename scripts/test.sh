#!/usr/bin/env bash
# Unit tests (C++, Rust, Python), the task-ID check and the bar self-tests
# on the small profile.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/build.sh
(cd engine/build && ctest --output-on-failure)
cargo test --workspace --offline --release
python3 -I mock-services/test_services.py
target/release/gm gen all --profile small
target/release/gm check selftest --profile small
echo
echo "bars on the small profile (NOT ELIGIBLE, for a quick look):"
target/release/gm check all --profile small || true
