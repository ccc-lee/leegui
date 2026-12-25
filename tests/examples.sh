#!/bin/sh
# Runs every example with a script that drives its page (tests/ui/NAME.js, given to the window through
# LEEGUI_TEST_JS) and compares the `test:` lines it reports with tests/ui/NAME.expect.
# Needs a desktop session (macOS). Usage: sh tests/examples.sh [NAME...]
cd "$(dirname "$0")/.."
names="$*"
[ -n "$names" ] || names="$(ls tests/ui/*.js | sed 's#tests/ui/##; s#\.js$##')"
fail=0
for n in $names; do
  if ! sh scripts/build.sh "examples/$n.lee" "build/$n" > "build/$n.build.log" 2>&1; then
    echo "$n: BUILD FAILED"; cat "build/$n.build.log"; fail=1; continue
  fi
  LEEGUI_TEST_JS="$(cat "tests/ui/$n.js")" "./build/$n" > "build/$n.out" 2>&1 &
  pid=$!
  ( sleep 60; kill $pid 2>/dev/null ) &
  watchdog=$!
  wait $pid 2>/dev/null
  kill $watchdog 2>/dev/null; wait $watchdog 2>/dev/null
  actual="$(grep '^test: ' "build/$n.out" | sed 's/^test: //')"
  expected="$(cat "tests/ui/$n.expect")"
  if [ "$actual" = "$expected" ]; then
    echo "$n: ok"
  else
    echo "$n: FAILED"; echo "--- expected"; echo "$expected"; echo "--- actual"; cat "build/$n.out"; fail=1
  fi
done
exit $fail
