#!/usr/bin/env bash
# Offline release build of the engine and the Rust workspace. No network
# access is needed: there are no outside dependencies.
set -euo pipefail
cd "$(dirname "$0")/.."
cmake -S engine -B engine/build -DCMAKE_BUILD_TYPE=Release >/dev/null
cmake --build engine/build -j"$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 4)"
features=""
if [ "$(uname -s)" = "Linux" ] && ! ls /usr/lib/*/libsqlite3.so /usr/lib64/libsqlite3.so /usr/lib/libsqlite3.so >/dev/null 2>&1; then
  echo "libsqlite3.so not found: building with the file-journal backend"
  features="--no-default-features"
fi
cargo build --release --offline --locked $features
if command -v tsc >/dev/null 2>&1; then (cd dashboard && tsc -p .); fi
echo "built engine/build/gm-engine and target/release/gm"
