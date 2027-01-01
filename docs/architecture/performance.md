# Performance

Rev: 3 | Updated: 2027-01-01 | Serves: NF-01 and NF-02 in `rules/alpha.md`

What was changed in RustyUI to make drawing faster, what was tried and left out, and what waits for GPUI.

## Results

Instructions for one draw, in millions, on Linux without a GPU. The counts are exact.

| Screen | Plain GPUI 0.3.0 | RustyUI before | RustyUI now | Now against GPUI |
|---|---|---|---|---|
| Rows of two texts and a button | 52.0 | 56.1 | 55.6 | 1.07x |
| Cards | 113.8 | 109.3 | 108.0 | 0.95x |
| Scrolling a `list` of 10,000 items | 3.1 | 8.9 | 4.2 | 1.35x |
| 100 rows with each control | not measured | 75.2 | 74.3 | |

In time, one draw of the list went from 1.09 to 0.56 ms (the middle of five runs). The times of the other screens
differ more between two runs than between before and now.

GPUI's `list` is the one compared with, as its rows may differ in height too. "Before" is alpha.4.

## What was done

| Step | Change | Effect |
|---|---|---|
| 1 | `cost.sh` measures a long list and the controls, and CI runs it with `--check 1.2 --check-list 1.5` | Keeps the other gains |
| 2 | The key of an item is hashed (`Hash`) instead of written as text (`Debug`). A list keeps its keys while the names stay the same | The list takes 53% fewer instructions |
| 3 | A widget reuses the list of what it read, notes a value once, joins a text group into one `String` and reserves the room for children | About 1% |
| 4 | A control looks up the theme once | About 0.5% of the controls |
| 5 | Less repeated work in the controls: tried and left out, see below | None |
| 6 | `select`: a widget follows a part of a value (U-22) | Fewer draws, where nothing else on the screen changed |
| 7 | `use_later`: slow work waits until the typing pauses (U-23) | Typing stays quick. Drawing is not cheaper |

`select` notes the read with a check that runs `part` again. `flush` asks it before it tells GPUI to draw. If a whole
value changed as well, the check is skipped, since an item that it looks for may be gone.

`use_later` is a state and a timer. A new value restarts the timer, up to the longest wait. The waits of 50 and 250
milliseconds are guesses, not measurements.

## Tried and left out

| Idea | Result |
|---|---|
| Keep the worked out `Style` of a box from layout to paint | The cards got 1.3% slower: the copy costs more than working it out again |
| Keep the `Div` of a button behind a pointer, so that it is not copied, and copy one palette instead of four | 0.2% |
| Make the focus ring only when it shows | It was so already |

What is left in a profile is nearly all GPUI and the allocator. No function of RustyUI itself takes more than 0.7% of a
draw of the cards.

## Left for the GPUI work

These would be done twice, as GPUI's view reuse changes the same code:

- `Hosts::end_drawing` goes over all widgets after every draw.
- `Rc` clones and guards in `MountedWidget`.
- The font of a text is looked up in every draw.

## What depends on GPUI

GPUI work is the owner's (U-30).

**Focus in long lists.** When no visible row has the focus, GPUI's list goes over every row that has a focus handle,
and RustyUI gives one to each row. Two small changes to GPUI would fix it: skip the search when nothing has the focus,
and look up the focused row directly.

**Drawing only what changed.** Any change draws the whole window. With 1,000 items, one change took about 26 ms in
alpha.4, against 16 ms in plain GPUI and 2 ms in GPUI with cached views. We do not build our own layer for this (U-30).
GPUI is building it:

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
6. `flush` skips the checks of `select` when a whole value changed, because every widget is then built. With reuse that
   is no longer so.

## Decided against

| Not doing | Why |
|---|---|
| Our own layout or a layer that skips widgets | U-30 |
| Asking app code to mark what may be skipped | BR-06 |
| An allocator built into the library | It is the app's choice |
| Build advice for apps | Dismissed by the owner |

## Measuring again

```sh
benchmarks/cost.sh          # instructions
benchmarks/cost.sh --time   # also time, with nothing else running
```

A change for speed stays only if it counts fewer instructions for its screen and no other screen gets slower.
