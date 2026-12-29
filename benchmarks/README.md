# Benchmarks

Three apps, each written in RustyUI, in plain GPUI and in React, with the same data, sizes and actions. The two Rust
versions run on the desktop and in a browser from the same source.

| App | Condition | What is on screen |
| --- | --- | --- |
| Todo | small app, mid | 40 rows with two buttons each, and a filter |
| Board | big app, harsh | 480 cards in six columns, all of them built (not a virtual list), 40 projects, a toolbar |
| Trading | big app, harsh | 10,000 quotes in a virtual table of ten columns, 60 watched stocks, 12 tiles, 100 trades, and a price tick that changes nearly all of it |

Results: not measured yet for this version.

## What a sample is

The time from the change of state until the frame is computed on the CPU.

- **RustyUI and GPUI:** the change, the build of the views, layout, text and paint, until `Window::draw` returns.
- **React:** the change, rendering, the DOM, style and layout, and the browser's own paint and commit on the main thread,
  which come from its trace.

The work of the GPU, and of the browser's raster threads, is not in it on any side. The benchmark machine has no GPU, so
these figures say nothing about how fast a frame reaches the screen on a machine with one.

An action runs 40 times to warm up and then 50 times. Opening runs 10 and then 15 times. Every sample checks that the
change reached the screen. All versions take turns in every round, and a figure is the median of the rounds.

## What to know before you quote a figure

- **Plain GPUI comes twice.** `GPUI` redraws every view. `GPUI cached` puts each repeated part in its own cached
  view, which takes more code and fixed sizes. React uses `memo` on the same parts. RustyUI has no such control.
- **RustyUI is not made for the web.** `web/patch.sh` changes a copy of it until it builds and starts there: no worker
  threads, a clock that works in a browser, and fonts inside the file. The fonts add about 0.8 MB.
- **First frame and memory use software drawing.** On the web that is WebGL2 on SwiftShader, on the desktop Vulkan on
  llvmpipe. Files come from the same machine, so the web figures have no download time.
- **Web memory is the whole browser.** Compare it with the figure of the empty page.
- **The buttons and scrollbars of RustyUI are its own.** They look a little different and do more than the plain ones.

## Run it

You need Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen` 0.2.131, Node 22 with Playwright and its Chromium,
the Liberation fonts, `xvfb-run`, and a Vulkan driver.

```sh
sh run.sh                                # build, time, and measure size, start and memory
sh run.sh times                          # only the times
node tables.js results                   # the tables above
NODE_PATH=$(npm root -g) node run.js shots shots  # pictures of all nine screens
```
