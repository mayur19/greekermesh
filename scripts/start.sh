#!/usr/bin/env bash
# Start the control-plane server and dashboard in the background.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p data/runtime
pidfile=data/runtime/gm.pid
if [ -f "$pidfile" ] && kill -0 "$(cat "$pidfile")" 2>/dev/null; then
  echo "already running (pid $(cat "$pidfile"))"; exit 0
fi
[ -x target/release/gm ] || { echo "run scripts/build.sh first"; exit 1; }
port="${GM_PORT:-7700}"
nohup target/release/gm serve --port "$port" > data/runtime/gm.log 2>&1 &
echo $! > "$pidfile"
sleep 0.5
echo "started pid $(cat "$pidfile"); dashboard http://127.0.0.1:$port/"
echo "workers, coordinator and provider daemon are not built yet (GM-152, GM-154, GM-204)"
