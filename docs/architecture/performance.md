# Performance plan

Rev: 1 | Updated: 2027-01-01 | Serves: NF-01 and NF-02 in `rules/alpha.md`

What we change in RustyUI to make drawing faster, in which order, and how each step is checked. **Nothing
here is built yet.**

## Where the time goes

RustyUI against plain GPUI 0.3.0, on Linux without a GPU:

| Screen | Instructions | Time |
|---|---|---|
| Rows of two texts and a button | 1.07x | about 1.14x |
| Cards | 0.96x | 1.15x and 1.24x in two runs |
| Scrolling a `list` of 10,000 items | 3.4x | about 4.5x |

Instruction counts are exact. Times come from a busy machine and only show the direction. Plain GPUI uses
`uniform_list` for the list, which needs rows of one height, so part of that gap is the price of rows that may
differ in height.

Three causes:

1. **List keys.** 49% of a list draw goes to `ItemKeys::next`. It makes the keys of all 10,000 items again,
   while about 25 rows are built.
2. **Memory allocations.** With another allocator and no change to the code, the cards went from 1.24x to 0.99x
   (mimalloc) and 1.07x (jemalloc).
3. **The whole window is drawn for each change.** With 1,000 items, one change takes about 26 ms, against 16 ms
   in plain GPUI and 2 ms in GPUI with cached views. RustyUI cannot fix this alone. See
   [What depends on GPUI](#what-depends-on-gpui).

## Steps

One pull request each, in this order. Gains without a measurement are marked as estimates.

| Step | Change | Files | Expected gain |
|---|---|---|---|
| P-01 | Speed check in CI | `benchmarks/`, `ci.yml` | None. It keeps the other gains |
| P-02 | Cheaper list keys | `view.rs`, `widgets/list.rs` | 35 to 45% fewer instructions per list draw (estimate) |
| P-03 | Fewer allocations while building | `runtime.rs`, `view.rs`, `state.rs` | Cards at 1.1x or less with the default allocator (goal) |
| P-04 | Less repeated text, style and theme work | `widgets/` | Not known |
| P-05 | Less bookkeeping per widget | `mount.rs` | Small |
| P-06 | `select` on atoms | `state.rs`, `runtime.rs` | Fewer draws |
| P-07 | Urgent and less urgent updates | Not designed | Input stays quick during heavy updates |
| P-08 | Build advice for apps | `README.md` | Not known for link-time optimization |

### P-01 Speed check in CI

- Add list scrolling (100, 1,000 and 10,000 items) and a screen full of controls to `benchmarks/cost.sh`.
- Also compare `list` with GPUI's `list`, which allows rows of different heights.
- Run `cost.sh --check 1.2` on Linux in CI. Add the list to the check after P-02.
- Measure again what is in `benchmarks/results/gpui.jsonl` and `ablation.jsonl`. Those numbers are older than alpha.4.

### P-02 Cheaper list keys

Today every key is written as text, hashed, and put in a map that finds items with the same key:

```rust
write!(self.written, "{name:?}");
let key = Key::named(&self.written);
self.counts.entry(key).or_default();
```

- Hash the key itself, with a 128-bit hasher that takes 8 bytes at a time. `KeyHasher` does not fit: it gives
  64 bits and takes text byte by byte.
- `list()` only makes these raw keys. `keep_rows` compares them with those of the last draw. If they are the
  same, it uses the finished keys again and needs no map.
- If they differ, make the map once, with its size reserved.
- `each` uses the same hasher.

**API change:** a key must be `Hash` instead of `Debug`, for `list` and `each`. Numbers and text work as before. A
float key no longer compiles.

**Must stay true:** items with the same key are all drawn and told apart by their order. State follows an item
when the order changes.

### P-03 Fewer allocations while building

- `track` starts a new `Vec` for each widget that reads a value. `note_build` gets the one of the last build back,
  so keep it for the next widget.
- Note a value once per widget, also when the widget reads it several times.
- Write a group such as `("Count: ", count)` into one `String`, not one per part and one more for the result.
- Reserve the room for children up front.
- Each `Callback` allocates an `Rc`. Measure its share before changing it.

### P-04 Less repeated text, style and theme work

- Read the theme with `THEME.with(..)` instead of copying all of it with `THEME.get()`.
- Keep the font found for a text style. An unchanged text is not shaped again today, but its font is looked up in
  every draw.
- Keep the `Style` from layout for clipping instead of working it out twice.
- Make the focus `Ring` only for a control that has focus.

### P-05 Less bookkeeping per widget

- `Hosts::end_drawing` goes over all widgets after every draw. Do that only when one is gone.
- Make fewer `Rc` clones and guards in `MountedWidget`.
- Leave out any part that shows no gain.

### P-06 `select` on atoms

A widget that reads one field of an atom is drawn again when any field changes. With `select` it only follows that
field (U-22):

```rust
let name = USER.select(|user| &user.name);
```

It acts like a derived value that belongs to the widget. `flush` already skips a widget when the derived value it
read stayed the same. The final form goes into `docs/api.md`.

### P-07 Urgent and less urgent updates

Typing and pressing come first, heavy updates may wait, like transitions in React (U-23). This needs a design of
its own first.

### P-08 Build advice for apps

- Measure link-time optimization and `codegen-units = 1` before advising them.
- Name mimalloc and jemalloc as an option. The app picks its allocator, never the library.

## When a step is done

- All tests pass, and new behaviour has tests.
- `benchmarks/cost.sh` counts fewer instructions for the screen that the step is about.
- No other measured screen got slower.
- App code needs no performance control (BR-06), and list items stay a plain `Vec` (U-22).

## What depends on GPUI

GPUI work is the owner's (U-30), so this is not part of the steps above.

**Focus in long lists.** When no visible row has the focus, GPUI's list goes over every row that has a focus handle,
and RustyUI gives one to each row. It takes an estimated 5 to 7% of a list draw. Two small changes to GPUI would fix
it: skip the search when nothing has the focus, and look up the focused row directly.

**Drawing only what changed.** We do not build our own layer for this (U-30). GPUI is building it:

| GPUI work | State on 2027-01-01 |
|---|---|
| Each view keeps its own frame record, [zed-industries/gpui#648](https://github.com/zed-industries/gpui/pull/648) | Merged, not in 0.3.0 |
| Focus and presses leave other views alone, [zed-industries/gpui#884](https://github.com/zed-industries/gpui/pull/884) | Open |
| Draw a view without the views around it | Planned in #648 |
| Keep every entity by default, without a fixed size | Planned in #648 |

RustyUI has to change before it can use this:

1. `Widget::build` uses up the props, so a widget cannot be drawn without its parent. Its `Host` must keep them.
2. `Hosts::end_drawing` drops each widget that was not laid out. A widget that GPUI reuses would lose its state. Each
   widget must own the hosts of its children, and tidy them only when it is built itself.
3. A parent that is built again hands new props to its children. Only children with equal props can be kept, and
   closures cannot be compared.
4. The place, the direction of a row and the order of drawing come from around a widget. GPUI does not check them
   before it reuses a view, so each widget must keep them.
5. `undrawn` in the runtime is cleared when any widget is built. It must be cleared when the draw ends.

Number 2 can be done early. The others wait until GPUI's design has settled.

## Decided against

| Not doing | Why |
|---|---|
| Our own layout or a layer that skips widgets | U-30 |
| Asking app code to mark what may be skipped | BR-06 |
| An allocator built into the library | It is the app's choice |

## Measuring again

```sh
benchmarks/cost.sh          # instructions
benchmarks/cost.sh --time   # also time, with nothing else running
```

The list is not in `cost.sh` until P-01. Until then:

```sh
CARGO_TARGET_DIR=target cargo build --release --locked --manifest-path benchmarks/gpui/Cargo.toml
GPUI_HEADLESS=1 valgrind --tool=callgrind \
  --toggle-collect='<gpui::window::Window>::draw' \
  target/release/bench list rustyui
```

Use `gpui_raw` in place of `rustyui` for plain GPUI.
