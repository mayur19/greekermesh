#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
pidfile=data/runtime/gm.pid
if [ ! -f "$pidfile" ]; then echo "not running"; exit 0; fi
pid=$(cat "$pidfile")
# Graceful drain on shutdown is GM-513; until then this just stops it.
kill "$pid" 2>/dev/null || true
rm -f "$pidfile"
echo "stopped $pid"
