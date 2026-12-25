#!/bin/sh
# Builds leegui's native part: the Rust (Tauri) static library native/target/release/libleegui_native.a,
# and native/target/release/link-flags.txt, the system libraries a program linking it needs.
# Needs cargo; on Linux also the WebKitGTK development packages.
set -e
cd "$(dirname "$0")"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
cargo rustc --release --quiet -- --print native-static-libs 2> target-libs.log || { cat target-libs.log; exit 1; }
grep 'native-static-libs:' target-libs.log | sed 's/.*native-static-libs: //' \
  | awk '{ for (i = 1; i <= NF; i++) { t = $i; if (t == "-framework") { i++; t = t " " $i }
           if (!(t in seen)) { seen[t] = 1; out = out (out == "" ? "" : " ") t } } print out }' \
  > target/release/link-flags.txt
rm -f target-libs.log
echo "built: native/target/release/libleegui_native.a"
echo "links: $(cat target/release/link-flags.txt)"
