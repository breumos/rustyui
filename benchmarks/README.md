# Benchmarks

Five apps, each written in RustyUI, in plain GPUI and in React, with the same data, sizes and actions. The two Rust
versions run on the desktop and in a browser from the same source.

| App | Condition | What is on screen |
| --- | --- | --- |
| Todo | small app, mid | 40 rows with two buttons each, and a filter |
| Board | big app, harsh | 480 cards in six columns, all of them built (not a virtual list), 40 projects, a toolbar |
| Trading | big app, harsh | 10,000 quotes in a virtual table of ten columns, 60 watched stocks, 12 tiles, 100 trades, and a price tick that changes nearly all of it |
| Chat | mid | 200 messages of different heights, all of them built, 40 channels, and a text field |
| Dashboard | big app, mid | 480 metrics, each inside a host, a service and a region, which are widgets that take children |

What the less obvious actions do:

- **hover a button:** the pointer moves on or off a button of one card.
- **drag divider:** the projects get 2 px wider, so all 480 cards get narrower.
- **type a letter:** a real key press goes to the focused field, and a counter beside it changes.
- **stream words:** the newest message, at the top, gets two more words, as when an assistant answers. When it gets a new
  line, all messages below it move.
- **scroll long page:** 100 px through all 200 messages.
- **progress bar frame:** one small bar gets 1 px wider, as in each frame of an animation that the app drives.

## Results

Measured on 2026-12-29 with RustyUI 0.1.0-alpha.4, GPUI 0.3.0 and React 19.3, on a Linux cloud machine with 4 cores at
2.3 GHz and no GPU. Milliseconds of CPU work per action, the median of 5 rounds, with the lowest and highest round in
brackets. Lower is better. [`results/tables.md`](results/tables.md) also has the 95th percentile and the ratios.

In a browser:

| App | Action | GPUI web | GPUI cached web | RustyUI web | React |
| --- | --- | --- | --- | --- | --- |
| todo | open | 4.75 (4.53-4.97) | 4.84 (4.39-5.30) | 4.56 (3.96-4.69) | 2.78 (2.57-2.87) |
| todo | toggle one | 1.58 (1.30-1.69) | 0.68 (0.64-0.71) | 1.52 (1.40-1.63) | 1.18 (0.96-1.33) |
| todo | add or delete one | 0.91 (0.89-0.91) | 1.04 (0.99-1.21) | 1.33 (1.32-1.35) | 1.89 (1.57-1.92) |
| todo | switch filter | 0.94 (0.93-0.96) | 1.04 (0.98-1.06) | 1.23 (1.22-1.25) | 1.95 (1.90-1.97) |
| board | open | 48.0 (42.7-50.0) | 49.3 (48.6-50.6) | 37.6 (36.0-39.2) | 46.9 (46.5-47.2) |
| board | edit one card | 15.1 (13.6-16.8) | 2.36 (2.31-2.41) | 13.7 (12.6-15.3) | 7.71 (7.64-7.93) |
| board | move one card | 14.9 (13.4-16.6) | 6.65 (6.51-6.95) | 17.9 (15.1-18.9) | 11.8 (11.7-12.2) |
| board | filter cards | 22.7 (20.5-24.9) | 25.2 (24.1-26.9) | 22.7 (20.5-23.6) | 26.4 (25.1-27.0) |
| trading | open | 10.7 (9.47-10.9) | 11.0 (9.74-11.2) | 9.38 (9.14-10.5) | 9.10 (8.79-9.30) |
| trading | live price tick | 5.19 (5.16-5.26) | 4.74 (4.69-4.84) | 4.97 (4.94-5.03) | 6.75 (6.27-6.78) |
| trading | sort 10,000 rows | 4.28 (4.25-4.35) | 3.55 (3.37-3.56) | 6.46 (6.43-6.56) | 7.54 (7.25-7.59) |
| trading | scroll table | 2.96 (2.92-2.97) | 2.30 (2.18-2.31) | 3.62 (3.56-4.21) | 2.97 (2.54-3.02) |

On the desktop, the same Rust source:

| App | Action | GPUI desktop | GPUI cached desktop | RustyUI desktop |
| --- | --- | --- | --- | --- |
| todo | open | 1.56 (1.52-1.59) | 1.57 (1.56-1.61) | 1.47 (1.42-1.49) |
| todo | toggle one | 0.62 (0.61-0.63) | 0.21 (0.21-0.22) | 0.69 (0.67-0.81) |
| todo | add or delete one | 0.66 (0.63-0.67) | 0.70 (0.69-0.70) | 0.91 (0.89-1.09) |
| todo | switch filter | 0.72 (0.70-0.73) | 0.76 (0.73-0.81) | 0.92 (0.89-1.04) |
| board | open | 43.0 (41.7-46.6) | 45.9 (36.5-47.6) | 33.2 (29.8-36.1) |
| board | edit one card | 15.3 (14.1-17.0) | 2.19 (2.13-2.23) | 12.2 (11.4-15.5) |
| board | move one card | 16.5 (13.6-16.5) | 6.41 (6.20-6.73) | 15.3 (14.7-15.7) |
| board | filter cards | 22.3 (20.7-23.8) | 24.3 (21.0-25.3) | 18.3 (18.0-18.7) |
| trading | open | 5.99 (5.84-6.00) | 5.62 (5.49-5.63) | 7.36 (7.33-7.46) |
| trading | live price tick | 4.26 (4.19-4.26) | 3.95 (3.82-4.00) | 3.81 (3.78-3.95) |
| trading | sort 10,000 rows | 3.80 (3.79-3.82) | 3.20 (3.14-3.24) | 6.49 (6.43-6.72) |
| trading | scroll table | 2.49 (2.45-2.53) | 1.91 (1.88-1.94) | 2.67 (2.65-2.74) |

Averaged over the 12 actions (geometric mean):

- RustyUI takes 1.05 times the time of plain GPUI on the desktop and 1.07 times on the web.
- The web build takes 1.37 (GPUI) and 1.40 (RustyUI) times the time of the desktop build.
- In the browser RustyUI is level with React (1.03). It wins where much of the screen changes and loses where one small
  part does, because it draws the whole window again. GPUI with cached views does not have that loss (0.71).

Size, start and memory:

|  | GPUI desktop | RustyUI desktop | GPUI web | RustyUI web | React |
| --- | --- | --- | --- | --- | --- |
| Size, MB | 29.40 | 33.69 | 11.37 | 13.38 | 0.27 |
| Size with gzip, MB | 11.66 | 13.52 | 4.26 | 5.04 | 0.08 |
| First frame of todo, ms | 151 | 153 | 402 | 443 | 46 |
| Memory of todo, MB | 143 | 144 | 581 | 578 | 369 |
| First frame of board, ms | 199 | 192 | 575 | 591 | 110 |
| Memory of board, MB | 191 | 181 | 601 | 601 | 417 |
| First frame of trading, ms | 159 | 162 | 411 | 464 | 64 |
| Memory of trading, MB | 149 | 152 | 583 | 582 | 378 |

An empty page in the same browser takes 339 MB.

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
  The height of a message depends on its text, so in the chat only the whole list and the channels are cached.
- **Hovering and scrolling a long page are work for the browser, not for React.** The figure of React is what the
  browser does on its main thread for them. An animation in CSS can also run without the main thread, which the
  progress bar here does not show.
- **Plain GPUI has no text field.** It uses the one from `gpui-base`, as RustyUI does.
- **Not covered:** images, charts, phones, and the time on a real GPU.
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
NODE_PATH=$(npm root -g) node run.js shots shots  # pictures of all fifteen screens
```
