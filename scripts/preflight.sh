#!/usr/bin/env bash
# Check the host before building. Never installs anything.
set -u
ok=0
check() { if command -v "$1" >/dev/null 2>&1; then echo "ok       $1 ($($1 --version 2>&1 | head -1))"; else echo "missing  $1  ($2)"; ok=1; fi; }
check cmake   "needed to build the C++ engine"
check c++     "C++20 compiler for the engine"
check cargo   "needed to build the Rust workspace"
check rustc   "needed to build the Rust workspace"
check python3 "needed for the fault proxy and the mock payout service"
if command -v tsc >/dev/null 2>&1; then echo "ok       tsc ($(tsc --version))"; else echo "optional tsc (only to rebuild the dashboard; compiled files are checked in)"; fi
if [ "$(uname -s)" = "Linux" ]; then
  if ls /usr/lib/*/libsqlite3.so /usr/lib64/libsqlite3.so /usr/lib/libsqlite3.so >/dev/null 2>&1; then
    echo "ok       libsqlite3 (system library)"
  else
    echo "missing  libsqlite3.so (build.sh falls back to the file journal)"
  fi
  grep -o -w -E 'avx2|fma|avx512f' /proc/cpuinfo 2>/dev/null | sort -u | tr '\n' ' ' | sed 's/^/flags    /'; echo
fi
echo "cpus     $(getconf _NPROCESSORS_ONLN 2>/dev/null || echo ?)"
df -h . | tail -1 | awk '{print "disk     " $4 " free here (the full profile needs about 1 GB)"}'
exit $ok
