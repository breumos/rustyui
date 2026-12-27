#!/bin/sh
# Builds RustyUI for the browser and runs benchmarks/PLAN.md in the installed Chromium.
# Needs: the wasm32-unknown-unknown target, wasm-bindgen 0.2.131 ($WASM_BINDGEN or PATH), node with
# playwright, Liberation fonts; wasm-opt ($WASM_OPT or PATH) is optional. Arguments: values of N.
set -eu
here=$(cd "$(dirname "$0")" && pwd)/web
site=${CARGO_TARGET_DIR:-$here/target}/site
"$here/build.sh" "$site"
node "$here/run.js" "$site" "$@"
