#!/bin/sh
# Opens a window that drives itself and checks what Lee saw. Needs a desktop session (macOS).
set -e
cd "$(dirname "$0")/.."
sh scripts/build.sh tests/Smoke.lee build/Smoke > /dev/null
expected="$(sed -n 's/^-- expect: //p' tests/Smoke.lee)"
./build/Smoke > build/smoke.out 2>&1 &
pid=$!
( sleep 30; kill $pid 2>/dev/null ) &
watchdog=$!
wait $pid || true
kill $watchdog 2>/dev/null || true
wait $watchdog 2>/dev/null || true
actual="$(cat build/smoke.out)"
if [ "$actual" = "$expected" ]; then
  echo "smoke: ok"
else
  echo "smoke: FAILED"; echo "expected:"; echo "$expected"; echo "actual:"; echo "$actual"; exit 1
fi
