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
2.1 GHz and no GPU. Milliseconds of CPU work per action, the median of 5 rounds, with the lowest and highest round in
brackets. Lower is better. [`results/tables.md`](results/tables.md) also has the 95th percentile and the ratios.

In a browser:

| App | Action | GPUI web | GPUI cached web | RustyUI web | React |
| --- | --- | --- | --- | --- | --- |
| todo | open | 6.00 (5.47-7.48) | 6.14 (5.91-8.43) | 5.87 (5.31-6.60) | 2.96 (2.90-4.35) |
| todo | toggle one | 2.00 (1.79-2.14) | 0.89 (0.85-0.97) | 1.84 (1.74-2.67) | 1.42 (1.30-1.79) |
| todo | add or delete one | 1.31 (1.19-1.72) | 1.36 (1.33-1.60) | 1.72 (1.69-1.90) | 1.96 (1.79-2.19) |
| todo | switch filter | 1.30 (1.23-1.41) | 1.39 (1.36-1.72) | 1.60 (1.58-1.88) | 2.19 (1.90-2.61) |
| board | open | 70.2 (65.7-75.2) | 67.5 (64.5-68.2) | 54.9 (52.9-59.9) | 55.6 (55.0-55.7) |
| board | edit one card | 35.4 (31.3-36.3) | 3.47 (3.32-3.79) | 23.3 (21.9-29.1) | 7.02 (6.80-7.41) |
| board | move one card | 33.9 (33.3-35.7) | 13.6 (12.1-23.7) | 29.0 (27.0-36.7) | 11.8 (10.9-12.9) |
| board | filter cards | 40.3 (38.6-44.3) | 40.8 (37.2-43.4) | 35.8 (33.0-41.1) | 33.4 (27.4-35.2) |
| board | hover a button | 35.6 (31.9-52.9) | 3.75 (3.46-4.47) | 28.3 (25.1-41.5) | 5.55 (4.86-6.73) |
| board | drag divider | 56.4 (55.5-79.1) | 40.9 (40.3-44.6) | 47.1 (43.0-56.7) | 38.2 (36.8-44.1) |
| trading | open | 12.9 (10.8-14.9) | 12.8 (10.3-13.5) | 12.4 (11.0-16.5) | 10.3 (9.45-13.0) |
| trading | live price tick | 6.89 (6.86-7.24) | 6.46 (6.35-6.72) | 6.83 (6.59-7.83) | 7.65 (7.33-9.27) |
| trading | sort 10,000 rows | 5.72 (5.46-5.95) | 4.66 (4.60-4.80) | 9.10 (8.74-9.51) | 8.68 (8.52-11.9) |
| trading | scroll table | 4.09 (3.81-4.51) | 3.11 (3.06-3.16) | 5.04 (4.62-5.30) | 3.51 (3.09-3.68) |
| chat | open | 30.8 (30.5-34.4) | 30.5 (30.0-48.6) | 27.9 (27.4-28.1) | 13.2 (12.4-19.1) |
| chat | type a letter | 4.43 (4.29-6.63) | 1.02 (0.92-1.26) | 4.00 (3.91-4.06) | 2.41 (2.34-3.00) |
| chat | stream words | 4.83 (4.13-4.96) | 4.50 (4.27-6.31) | 4.05 (3.97-4.37) | 2.32 (2.16-2.91) |
| chat | scroll long page | 4.03 (3.82-4.13) | 3.94 (3.64-4.12) | 3.54 (3.41-3.60) | 0.37 (0.36-0.46) |
| dashboard | open | 18.2 (17.3-33.8) | 18.2 (17.2-21.9) | 13.7 (13.2-22.1) | 15.5 (14.9-24.5) |
| dashboard | change one deep value | 4.22 (4.20-6.24) | 1.32 (1.20-1.87) | 4.08 (3.71-5.09) | 3.37 (3.02-4.13) |
| dashboard | progress bar frame | 4.24 (4.05-6.82) | 1.19 (1.10-1.71) | 3.87 (3.80-6.51) | 3.16 (2.99-4.13) |
| dashboard | switch theme | 10.7 (9.98-19.1) | 9.86 (9.30-18.5) | 6.86 (6.71-11.2) | 6.97 (6.30-9.71) |

On the desktop, the same Rust source:

| App | Action | GPUI desktop | GPUI cached desktop | RustyUI desktop |
| --- | --- | --- | --- | --- |
| todo | open | 1.99 (1.92-4.15) | 2.10 (2.01-3.10) | 1.93 (1.85-2.68) |
| todo | toggle one | 0.89 (0.84-2.02) | 0.32 (0.30-0.56) | 0.97 (0.93-1.03) |
| todo | add or delete one | 0.92 (0.91-0.99) | 1.02 (0.96-1.55) | 1.27 (1.23-1.42) |
| todo | switch filter | 1.03 (0.93-1.44) | 1.09 (1.06-1.57) | 1.24 (1.17-1.29) |
| board | open | 64.3 (62.4-66.9) | 61.3 (58.7-65.2) | 47.7 (46.0-51.5) |
| board | edit one card | 31.8 (29.5-33.5) | 3.06 (3.00-3.36) | 23.0 (22.1-28.8) |
| board | move one card | 31.5 (27.3-32.9) | 11.7 (11.3-14.3) | 29.8 (27.9-33.9) |
| board | filter cards | 37.4 (36.4-39.0) | 35.6 (34.7-37.4) | 31.9 (29.3-36.0) |
| board | hover a button | 35.4 (32.4-37.3) | 3.08 (3.01-3.38) | 25.6 (24.0-26.4) |
| board | drag divider | 56.3 (52.1-59.5) | 39.2 (38.2-43.6) | 42.3 (39.9-43.8) |
| trading | open | 7.94 (7.68-8.26) | 7.28 (7.04-9.02) | 9.41 (9.28-9.63) |
| trading | live price tick | 6.01 (5.59-6.12) | 5.43 (5.26-5.79) | 5.38 (4.97-5.74) |
| trading | sort 10,000 rows | 5.55 (5.06-6.24) | 4.26 (4.09-4.32) | 9.45 (9.03-9.82) |
| trading | scroll table | 3.49 (3.34-3.63) | 2.56 (2.51-2.69) | 3.95 (3.71-4.10) |
| chat | open | 27.3 (25.6-27.6) | 27.0 (26.9-27.8) | 23.3 (22.0-25.2) |
| chat | type a letter | 3.85 (3.53-3.96) | 0.80 (0.75-0.83) | 3.14 (2.86-3.18) |
| chat | stream words | 3.96 (3.75-4.14) | 4.00 (3.73-4.12) | 3.34 (3.28-3.41) |
| chat | scroll long page | 3.29 (3.27-3.60) | 3.43 (3.16-3.60) | 2.79 (2.75-2.89) |
| dashboard | open | 17.6 (15.8-18.0) | 15.2 (14.7-18.1) | 11.0 (10.9-11.3) |
| dashboard | change one deep value | 4.16 (3.95-4.59) | 1.00 (0.99-1.16) | 3.33 (3.03-5.05) |
| dashboard | progress bar frame | 4.24 (3.94-4.45) | 0.96 (0.91-1.00) | 3.14 (2.87-4.70) |
| dashboard | switch theme | 9.76 (9.06-14.5) | 8.28 (7.57-9.27) | 5.62 (5.17-9.09) |

Averaged over the 22 actions (geometric mean):

- RustyUI takes 0.90 times the time of plain GPUI on the desktop and 0.92 times on the web.
- The web build takes 1.22 (GPUI) and 1.27 (RustyUI) times the time of the desktop build.
- In the browser RustyUI takes 1.53 times the time of React. It loses most where little or nothing in the app changes,
  such as hovering a button, editing one card or scrolling a long page, because it draws the whole window again. It wins
  on the price tick, on adding, deleting and filtering todos, and on opening the dashboard. GPUI with cached views is
  level with React (0.99).

Size, start and memory:

|  | GPUI desktop | RustyUI desktop | GPUI web | RustyUI web | React |
| --- | --- | --- | --- | --- | --- |
| Size, MB | 33.68 | 35.34 | 13.43 | 14.37 | 0.28 |
| Size with gzip, MB | 13.49 | 14.18 | 5.05 | 5.43 | 0.08 |
| First frame of todo, ms | 178 | 177 | 613 | 593 | 78 |
| Memory of todo, MB | 144 | 146 | 587 | 579 | 374 |
| First frame of board, ms | 276 | 256 | 760 | 798 | 142 |
| Memory of board, MB | 193 | 183 | 619 | 625 | 425 |
| First frame of trading, ms | 177 | 187 | 535 | 551 | 91 |
| Memory of trading, MB | 151 | 153 | 597 | 603 | 385 |
| First frame of chat, ms | 204 | 202 | 621 | 647 | 90 |
| Memory of chat, MB | 154 | 153 | 589 | 603 | 391 |
| First frame of dashboard, ms | 179 | 187 | 550 | 599 | 86 |
| Memory of dashboard, MB | 155 | 152 | 594 | 587 | 389 |

An empty page in the same browser takes 344 MB.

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
