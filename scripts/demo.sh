#!/usr/bin/env bash
# Demonstration scenarios. Each one names the task that blocks it; the
# runnable versions are GM-611. What works today runs for real.
set -uo pipefail
cd "$(dirname "$0")/.."
[ -x target/release/gm ] || { echo "run scripts/build.sh first"; exit 1; }
echo "== this device"
target/release/gm probe
echo
echo "== reference networks (generated, verified on load)"
target/release/gm gen networks --profile small >/dev/null && target/release/gm networks
echo
echo "== one request through the float reference, split across 3 stages"
engine/build/gm-engine ref --profile small --net 2 --tokens 1,2,3,4,5 --max-new 8 --stages 0,2,4,6
echo
cat <<'TXT'
== scenarios not runnable yet
  1. three local providers register and are qualified          GM-252, GM-256
  2. a request is placed across 3 workers and streamed         GM-302, GM-154, GM-503
  3. a worker is killed mid-stream; the stream continues        GM-354
  4. a partition shorter than 2 s is ridden out                 GM-352
  5. a cheating provider is caught and slashed with evidence    GM-401, GM-406
  6. a provider pauses; sessions drain off it                   GM-207, GM-168
  7. usage is billed and a settlement window is paid out once   GM-453, GM-456, GM-457
TXT
