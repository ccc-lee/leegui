#!/bin/sh
# Runs every example with a script that drives its page (tests/ui/NAME.js, given to the window through
# LEEGUI_TEST_JS) and compares the `test:` lines it reports with tests/ui/NAME.expect.
# Needs a desktop session (macOS). Usage: sh tests/examples.sh [--vm] [NAME...]
# Native programs from `lee build` by default; --vm runs them on the VM with `lee run`.
cd "$(dirname "$0")/.."
vm=""
if [ "$1" = "--vm" ]; then vm=1; shift; fi
mkdir -p build
names="$*"
[ -n "$names" ] || names="$(ls tests/ui/*.js | sed 's#tests/ui/##; s#\.js$##')"
fail=0
for n in $names; do
  if [ -n "$vm" ]; then
    set -- lee run "examples/$n.lee"
  elif lee build -o "build/$n" "examples/$n.lee" > "build/$n.build.log" 2>&1; then
    set -- "./build/$n"
  else
    echo "$n: BUILD FAILED"; cat "build/$n.build.log"; fail=1; continue
  fi
  LEEGUI_TEST_JS="$(cat "tests/ui/$n.js")" "$@" > "build/$n.out" 2>&1 &
  pid=$!
  ( sleep 120; kill $pid 2>/dev/null ) &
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
