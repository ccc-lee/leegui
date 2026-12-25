#!/bin/sh
# Builds a Lee program that uses GUI: sh scripts/build.sh examples/Hello.lee [OUT]  (default build/Hello).
# Run `sh native/build.sh` once first.
set -e
src="$1"
[ -n "$src" ] || { echo "usage: sh scripts/build.sh FILE.lee [OUT]" >&2; exit 2; }
root="$(cd "$(dirname "$0")/.." && pwd)"
out="${2:-build/$(basename "$src" .lee)}"
lib="$root/native/target/release/libleegui_native.a"
flags="$root/native/target/release/link-flags.txt"
[ -f "$lib" ] && [ -f "$flags" ] || { echo "missing $lib: run sh native/build.sh first" >&2; exit 1; }
mkdir -p "$(dirname "$out")"
set -- --ffi "$lib"
for f in $(cat "$flags"); do set -- "$@" --ffi "$f"; done
if [ "$(uname)" = "Darwin" ]; then
  # The window needs the main thread: leegui_entry keeps it and runs the program's main on another.
  set -- "$@" --ffi "-Wl,-e,_leegui_entry"
fi
lee build -o "$out" "$@" "$src"
echo "built: $out"
