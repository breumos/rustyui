#!/bin/sh
# Builds every binary for the browser into $1/{pkg,index.html}. Needs wasm-bindgen 0.2.131 in $WASM_BINDGEN or PATH.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
out=$1
target=${CARGO_TARGET_DIR:-$here/target}
cd "$here"
"$here/patch.sh"
cargo build --release --target wasm32-unknown-unknown --bins
mkdir -p "$out/pkg"
cp index.html "$out/"
for wasm in "$target"/wasm32-unknown-unknown/release/*.wasm; do
    "${WASM_BINDGEN:-wasm-bindgen}" --target web --no-typescript --out-dir "$out/pkg" "$wasm"
done
