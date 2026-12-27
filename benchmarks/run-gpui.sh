#!/usr/bin/env bash
# Builds and runs the RustyUI and plain GPUI benchmarks of PLAN.md. Writes results/gpui*.jsonl.
# Run it with nothing else running. Needs xvfb-run and a Vulkan driver for the process figures.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
export CARGO_TARGET_DIR="$here/../target"
# The toolchain is chosen by the directory: start in the repository so rust-toolchain.toml applies.
cd "$here/.."
cargo build --release --locked --manifest-path "$here/gpui/Cargo.toml"
programs=$(cd "$CARGO_TARGET_DIR/release" && pwd)
results="$here/results"
mkdir -p "$results"
out=$(mktemp)
trap 'rm -f "$out"' EXIT

# Timed runs: GPUI's headless windows, with the real text system and no presentation.
for impl in rustyui gpui_raw gpui_cached; do
    for n in 100 1000 5000; do
        GPUI_HEADLESS=1 "$programs/bench" run "$impl" "$n" | tee -a "$out"
    done
    GPUI_HEADLESS=1 "$programs/bench" list "$impl" | tee -a "$out"
done
grep -v '^PHASES ' "$out" >"$results/gpui.jsonl"
sed -n 's/^PHASES //p' "$out" >"$results/gpui-phases.jsonl"

env -u WAYLAND_DISPLAY -u GPUI_HEADLESS xvfb-run -a -s '-screen 0 1920x1080x24' \
    python3 -I "$here/gpui/process.py" "$programs" | tee "$results/gpui-process.jsonl"
