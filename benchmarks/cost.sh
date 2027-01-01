#!/usr/bin/env bash
# What RustyUI costs against plain GPUI for the same screen: one item of many changes, or a long list
# scrolls.
#
#   benchmarks/cost.sh                 instructions per draw (callgrind), ratios
#   benchmarks/cost.sh --time          plus interleaved timed runs and the median ratio
#   benchmarks/cost.sh --check 1.5     exit 1 if the instruction ratio of a screen against plain
#                                      GPUI is above 1.5
#   benchmarks/cost.sh --check 1.2 --check-list 1.5    another limit for the list
#
# Screens: item (1,000 rows of two texts and a button), cards (1,000 columns with padding, radius,
# border, a bold title, a muted text and a row of a text and two buttons) and list (10,000 of the
# rows in a virtual list, 160 pixels scrolled before each drawing). `raw`, `raw_cards` and
# `raw_list` are plain GPUI and are the yardstick. `rui_controls` (100 rows of each form control)
# has no counterpart there: compare its count with the one before a change. `raw_equal` is `raw` with what RustyUI's button also gives the user
# (Tab focus, Enter and Space, a focus ring, disabled handling), as an extra reference. The cards
# of plain GPUI use the button of `raw`, which has none of that.
#
# ABLATE=/path/to/ablate skips the build and measures that binary (it must know the variants).
# DRAWS (default 4) is the number of counted drawings under callgrind: the count per draw is the
# same at 4 and at 10 within 0.1%. ROUNDS (default 5) is the number of interleaved rounds of --time.
# Instructions are exact and do not depend on the load. Time does: run --time with nothing else.
set -euo pipefail

time_too=0
check=""
check_list=""
while [ $# -gt 0 ]; do
    case "$1" in
        --time) time_too=1 ;;
        --check)
            check="${2:?--check needs a ratio}"
            shift
            ;;
        --check-list)
            check_list="${2:?--check-list needs a ratio}"
            shift
            ;;
        *)
            echo "usage: cost.sh [--time] [--check <ratio>] [--check-list <ratio>]" >&2
            exit 2
            ;;
    esac
    shift
done

here=$(cd "$(dirname "$0")" && pwd)
export CARGO_TARGET_DIR="$here/../target"
# The toolchain is chosen by the directory: start in the repository so rust-toolchain.toml applies.
cd "$here/.."
if [ -z "${ABLATE:-}" ]; then
    cargo build --release --locked --manifest-path "$here/gpui/Cargo.toml" --bin ablate >&2
    ABLATE="$(cd "$CARGO_TARGET_DIR/release" && pwd)/ablate"
fi
draws="${DRAWS:-4}"
rounds="${ROUNDS:-5}"
variants="raw raw_equal rui_full raw_cards rui_cards raw_list rui_list rui_controls"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Instructions: only the counted drawings are collected (`counted_draw`). They are exact, so the
# runs go side by side.
for v in $variants; do
    (
        SAMPLES="$draws" GPUI_HEADLESS=1 valgrind --tool=callgrind --toggle-collect='*counted_draw*' \
            --callgrind-out-file="$work/$v.out" "$ABLATE" "$v" >"$work/$v.json" 2>"$work/$v.err"
    ) &
done
wait
for v in $variants; do
    collected=$(sed -n 's/^==[0-9]*== Collected : *//p' "$work/$v.err")
    if [ -z "$collected" ]; then
        echo "no callgrind count for $v:" >&2
        tail -5 "$work/$v.err" >&2
        exit 1
    fi
    echo "$v $((collected / draws))" >>"$work/instructions"
done

# Time: one run of each variant per round, in turn, so that a slow minute hits all of them.
if [ "$time_too" = 1 ]; then
    for round in $(seq "$rounds"); do
        for v in $variants; do
            ms=$(GPUI_HEADLESS=1 "$ABLATE" "$v" | sed -n 's/.*"median_ms":\([0-9.]*\).*/\1/p')
            echo "$round $v $ms" >>"$work/time"
        done
    done
fi

python3 -I - "$work" "$time_too" "$check" "$check_list" <<'PY'
import os, statistics, sys

work, time_too, check, check_list = sys.argv[1], sys.argv[2] == "1", sys.argv[3], sys.argv[4]
instr = {k: int(v) for k, v in (l.split() for l in open(f"{work}/instructions"))}
pairs = [
    ("item", "rui_full", "raw"),
    ("item", "rui_full", "raw_equal"),
    ("cards", "rui_cards", "raw_cards"),
    ("list", "rui_list", "raw_list"),
    ("(extra)", "raw_equal", "raw"),
]

print("\ninstructions per draw (callgrind)")
for v, n in instr.items():
    print(f"  {v:<12} {n / 1e6:8.1f} M")

times = {}
if time_too:
    rows = [l.split() for l in open(f"{work}/time")]
    for rnd, v, ms in rows:
        times.setdefault(v, {})[int(rnd)] = float(ms)
    print("\nmedian draw time (ms), over the rounds")
    for v, by_round in times.items():
        print(f"  {v:<12} {statistics.median(by_round.values()):8.2f} ms")

print("\nratio, RustyUI over plain GPUI" + ("      instructions    time (median of per-round ratios)" if time_too else ""))
headline = {}
for screen, a, b in pairs:
    r = instr[a] / instr[b]
    line = f"  {screen:<8} {a} / {b:<10} {r:5.2f}x"
    if time_too:
        per_round = [times[a][i] / times[b][i] for i in times[a] if i in times[b]]
        line += f"      {statistics.median(per_round):5.2f}x"
    print(line)
    if b in ("raw", "raw_cards", "raw_list") and screen != "(extra)":
        headline[screen] = r

print("\nCOST " + " ".join(f"{k}={v:.2f}" for k, v in headline.items()))
failed = False
for screen, ratio in headline.items():
    limit = check_list if screen == "list" and check_list else check
    if limit and ratio > float(limit):
        print(f"CHECK FAILED: {screen} is {ratio:.2f}x plain GPUI, above {limit}x", file=sys.stderr)
        failed = True
    elif limit:
        print(f"check ok: {screen} is {ratio:.2f}x plain GPUI, at most {limit}x")
sys.exit(failed)
PY
