#!/bin/sh
# Builds everything, runs the benchmark, and writes results/. See README.md for what to install first.
# Usage: sh run.sh [build] [times] [process]. Without a word it does all three.
set -eu
cd "$(dirname "$0")"
# `require` finds a Playwright that is installed for all of Node.
export NODE_PATH="${NODE_PATH:-$(npm root -g)}"
for step in ${*:-build times process}; do
    case $step in
    build)
        CARGO_TARGET_DIR=$PWD/../target cargo build --release --locked --manifest-path desktop/Cargo.toml
        sh web/build.sh
        (cd react && npm ci --no-audit --no-fund && npm run build)
        ;;
    # Nothing else may run on the machine during these two.
    times) node run.js times results ;;
    process) xvfb-run -a -s '-screen 0 1920x1080x24' node run.js process results ;;
    *) echo "unknown step $step" >&2; exit 1 ;;
    esac
done
