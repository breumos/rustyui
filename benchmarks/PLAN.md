# Benchmark plan: RustyUI, raw GPUI and React do the same work

Window or viewport: 1200x800, scale 1, release or production build only.

## The screen
A header text "Header {n}", then a vertical scroll area (fills the rest) holding N items.
Item = row, gap 8, padding 4: text "Item {i}", text "{count}", button "Add".
Each item is its own widget/component with its own local `count` state. N = 100, 1000, 5000.

## Scenarios (id, what is timed)
- mount: the N items appear in an already open, warm window
- update_one: the local count of item N/2 changes
- update_header: root state changes; only the header text shows it
- update_all: one app-wide value, shown in every item as its count, changes
- remove_insert: keyed item N/2 is removed (one sample), then put back (one sample)
- list_scroll: virtual list of 10,000 such items, fixed row height 40, scrolled by 400 px per sample

At least 10 warm-up samples and 100 measured samples (mount: 3 and 20; any N=5000 case: 3 and 30).
Report median and p95 in milliseconds. Each sample must change what is on screen; assert that it did.

## What a sample covers
From the state change until the screen is fully computed on the CPU: app code, diff or rebuild,
style, layout, text shaping, paint commands. Pixel filling (GPU, raster) is excluded on both sides,
because this machine has no GPU.
- GPUI: state set + one full `Window::draw`. A REAL text system is required: the test platform's fake
  one makes text free and voids the result. Check this explicitly.
- React: flushSync(set) + forced layout, plus the main-thread PrePaint/Paint/Layerize/Commit time
  taken from a Chromium trace. Also report script+layout alone.

## Output
JSON lines in benchmarks/results/<name>.jsonl:
{"impl":"rustyui|gpui_raw|gpui_cached|react|react_memo","scenario":"update_one","n":1000,"median_ms":1.2,"p95_ms":1.5,"samples":100,"note":""}
Each side has one script, benchmarks/run-<side>.sh, that builds and runs everything. Timed runs happen
later with nothing else running, so keep trial runs short.
