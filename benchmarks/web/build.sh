#!/bin/sh
# Builds the apps for the browser into dist/, optimised as for a release.
# Needs the wasm32-unknown-unknown target and wasm-bindgen 0.2.131 in $WASM_BINDGEN or PATH.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
export CARGO_TARGET_DIR="$here/../../target/web"
cd "$here"
sh ./patch.sh
npm ci --no-audit --no-fund --loglevel=error
cargo build --release --locked --target wasm32-unknown-unknown
rm -rf dist
mkdir dist
cp index.html dist/
optimise() {
    "${WASM_BINDGEN:-wasm-bindgen}" --target web --no-typescript --out-dir dist \
        "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/$1.wasm"
    ./node_modules/.bin/wasm-opt -O3 --all-features "dist/$1_bg.wasm" -o "dist/$1.opt"
    mv "dist/$1.opt" "dist/$1_bg.wasm"
}
optimise bench_gpui &
optimise bench_rustyui
wait $!
