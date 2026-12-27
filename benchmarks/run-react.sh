#!/usr/bin/env bash
# React side of the benchmark: install, production build, then measure in full Chromium.
# Writes benchmarks/results/react.jsonl and benchmarks/results/react-process.jsonl.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$HERE/react"
npm install --no-audit --no-fund --loglevel=error
npx vite build --logLevel=warn
node bench.cjs
