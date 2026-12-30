# Keeping what did not change

Rev: 1 | Updated: 2026-12-30 | Status: proposed, nothing here is built yet

Today one small change makes RustyUI build, lay out and paint the whole window again. This document says how a widget
that did not change can keep its last drawing, and what has to change in the code for that.

**In short:** put GPUI's own cached views under `#[widget]`. RustyUI decides when a widget changed, and GPUI keeps and
replays the drawing. App code stays the same. The first version covers widgets whose size does not depend on their
content. The rest needs changes in GPUI.

"Reading the code" below means RustyUI 0.1.0-alpha.4, GPUI 0.3.0 and gpui-base 1.1.0.

## What it is worth

Plain GPUI with cached views, in [the benchmarks](../../benchmarks/README.md), shows what is possible. Milliseconds in a
browser. The third column is not a forecast for RustyUI: that has to be measured.

| Action | RustyUI now | GPUI, cached | React | In the first version |
|---|---|---|---|---|
| Edit one card of 480 | 23.3 | 3.47 | 7.02 | Yes |
| Hover a button | 28.3 | 3.75 | 5.55 | Yes |
| Toggle one todo | 1.84 | 0.89 | 1.42 | Yes |
| Change one deep value | 4.08 | 1.32 | 3.37 | Yes |
| Progress bar frame | 3.87 | 1.19 | 3.16 | Yes |
| Type a letter in a chat | 4.00 | 1.02 | 2.41 | Partly: the messages have no fixed size |
| Move one card | 29.0 | 13.6 | 11.8 | Partly: the cards below it move |
| Add words to a message | 4.05 | 4.50 | 2.32 | No |
| Scroll a long page | 3.54 | 3.94 | 0.37 | No: everything moves |
| Drag a divider | 47.1 | 40.9 | 38.2 | No: every card gets another size |
| Open a screen, switch the theme | | | | No: everything is new |

## What happens now

1. A write marks the widgets that read the value. This is already exact (`runtime.rs`, `mark_readers`).
2. `flush` notifies the GPUI entity of each of those widgets.
3. GPUI draws the window. No widget is a GPUI view (`mount.rs`, `MountedWidget`), so there is nothing it could keep, and
   every widget is built, laid out and painted.

So RustyUI knows what changed and then does not use it. Only the text layouts are reused, by GPUI.

A hover does not even get that far: `style/states/pointer.rs` calls `window.refresh()`, which tells GPUI to ignore all
its caches.

## The design

### Who does what

| Question | Who answers it |
|---|---|
| Did the state that the widget read change? | RustyUI, as now |
| Did its props change? | RustyUI, new |
| Did its place, size, clipping, text style or opacity change? | GPUI, in the key of a cached view |
| Where is the last drawing kept, and how is it replayed? | GPUI |

RustyUI keeps no drawings and has no layout of its own. That follows U-30 in the [ledger](../ledger.md).

### When a widget is kept

All of these must be true:

1. Nothing that it, or a widget inside it, read has changed.
2. Its props are equal to the last ones.
3. Its size does not depend on its content.
4. Its place on the screen, and what it takes from around it, are the same.
5. No screen reader is on.
6. No other kept widget is around it or inside it.

If one is false, the widget is drawn as today. A widget that cannot be kept is slower, never wrong.

### Props

`#[widget]` writes the comparison, because it knows the type of each prop.

| Prop | Equal when |
|---|---|
| A type with `Clone` and `PartialEq` | The values are equal |
| `State<T>` | It is the same state |
| `Callback` | Always. The newest one is stored even when the widget is not built, so a press never runs an old closure. `latest` in `runtime.rs` does this already for a widget that is built |
| `Bind<T>` | It is the same state, and the same `bind` closure if that captures nothing. Otherwise never |
| `Children`, or a type without `Clone` or `PartialEq` | Never |

A prop that is never equal keeps the widget out of the cache. It does not stop the code from compiling.

### Size

A cached view of GPUI 0.3.0 is not measured. It gets its size from a style. So RustyUI looks at the outermost view that
the widget returned last time, and uses its size if that is settled without the content:

- **Kept:** `.height(40)` in a column that stretches it, `.width(200).height(8)`, `.grow().basis(0)` in a parent with a
  size.
- **Not kept:** a chat message whose height follows from its text, or a row as wide as its label.

RustyUI does not remember a measured size and use it again. It would be wrong as soon as the parent gets another width.

### One level

In GPUI 0.3.0 a cached view inside another one is risky to reuse on its own: when the outer one is replayed, the inner
one is not told where its drawing went. GPUI avoids that by drawing everything inside a view that changed.

So only one widget on each path is kept: the innermost one that can be. In the board that is the card, not the column.
The widgets above it are built each time, which is cheap next to 480 cards. A GPUI that is not released yet lifts this
limit (pull request 648 of `zed-industries/gpui`).

### When the props changed

The change is found during a drawing, and then it is too late to notify GPUI: the notice only counts for the next one.
So for that one drawing the widget is placed without the cache. The next drawing then misses once and fills the cache
again. That is one extra build of one widget.

## What breaks if we only turn it on

Reading the code shows these. Each one is a bug that users would see, so each needs its fix and its test first.

| # | Now | What would go wrong | Fix |
|---|---|---|---|
| 1 | `Hosts::end_drawing` drops every widget that was not laid out in this drawing | A kept widget **loses the state** of all that is inside it | Drop a widget only when the widget around it was built and did not place it |
| 2 | `flush` notifies the host of the widget that read the value | GPUI does not know a host inside a kept widget, so the **screen stays old** | Each host knows the kept widget around it, and that one is notified |
| 3 | Hover and press call `window.refresh()` | Correct, but nothing is ever kept | Notify the kept widget that the pointer is in. Refresh only for the whole window: the pointer leaves it, or the keyboard is put away |
| 4 | GPUI 0.3.0 does not replay the nodes for screen readers | Kept widgets **vanish for screen readers** (BH-02) | Keep nothing while `window.is_a11y_active()` |
| 5 | A widget is built while the window is laid out. A cached view is built later, in prepaint | What it takes from around it is gone: in a row or not, in a scroll or not, its place | Store these with the widget, set them again before it is built, and compare them |
| 6 | `z_index`, groups with a hover look, and tooltips pass values between a widget and what is around it | A wrong order, or a hover that stays | Do not keep a widget that uses one of these across its edge. Later, if it matters |
| 7 | `rem(..)` and `color_token(..)` can read `THEME` outside a build | Old colours or sizes after a theme change | A change of `THEME` refreshes the whole window |
| 8 | The outermost view gets its size from its parent | In a cached view it could shrink to its content | Put it in a box of exactly the size GPUI gives |
| 9 | Every test runs with a screen reader on (`testing.rs`) | Because of 4, **no test would ever use the cache** | Open the app without one too, and run the tests both ways |

Scrolling, motion and lists ask GPUI for `current_view()`. Today that is the whole window. Inside a kept widget it is
that widget, so they become local without a change.

## Scope of change

### In RustyUI

| File | Change | Size |
|---|---|---|
| `mount.rs` | The host becomes a GPUI view that can be cached. Decides whether a widget is kept. Fixes 1, 4, 5 and 8 | Large |
| `rustyui-macros/src/widget.rs` | Writes the comparison of props, and passes on callbacks of a widget that is not built | Medium |
| `runtime.rs` | Notifies the kept widget around a host. Stores callbacks without a build. Fixes 2 and 7 | Medium |
| `style/layout.rs`, `view.rs` | Say whether a view's size is settled without its content | Medium |
| `style/states/pointer.rs` | Fix 3: five calls of `window.refresh()` | Small |
| `widgets/list.rs`, `widgets/choice.rs` | Five more calls to look at. Those that move only the list notify it | Small |
| `state.rs` | `Bind` can be compared | Small |
| `order.rs`, `widgets/cover.rs`, `widgets/lanes.rs`, `style/motion/moving.rs` | Say when something passes the edge of a widget. Fixes 5 and 6 | Small |
| `testing.rs` and `tests/` | Fix 9, and the tests below | Medium |
| `docs/api.md` | "How it works underneath", and the rule below | Small |

### Not touched

- The API: no new function, no `memo`, no attribute (BR-06, and rule 5 of `docs/api.md`).
- The look and behaviour of every widget.
- gpui-base, and how GPUI does layout, text and the GPU work.

### One new rule for app code

A widget must read what can change from its props, a `State`, an atom or a derived value. One that looks at a clock, a
file or a global of its own shows the old value until something else changes it. Today it works by luck, because
everything is drawn again. This has to be in `docs/api.md`.

### In GPUI

None of this is needed for the first version.

| Missing in GPUI 0.3.0 | What it would add |
|---|---|
| Cached views inside cached views that are reused on their own (in work, 648) | Whole panels are skipped, and only the changed row in one is drawn |
| Cached views that take their size from their content | Chat messages, and most widgets that set no height |
| Replaying a drawing at another place | Scrolling a long page, rows below an inserted one |
| Replaying the nodes for screen readers | The same speed with a screen reader on |

## Steps

Each step can go to `main` alone, and the next one starts only when its check passes.

| Step | Work | Done when |
|---|---|---|
| 1. Trial | Keep the cards of the board, by hand, on a branch | "Edit one card" takes at most 4.2 ms in a browser, 1.2 times cached GPUI. If not, stop and find out why |
| 2. Safe ground | Fixes 1, 2, 7 and 9, with nothing kept yet | All tests pass, and no benchmark is slower |
| 3. Keep widgets | Props, size, one level, fixes 4, 5, 6 and 8 | Tests pass with and without a screen reader |
| 4. Local hover | Fix 3 | "Hover a button" takes at most 4.5 ms in a browser |
| 5. Measure | All 22 actions, 5 rounds | The numbers below |

**Targets for step 5:** the five actions marked Yes take at most 1.2 times cached GPUI, and no other action gets more
than 5% slower.

## Tests

| Test | Bug it catches |
|---|---|
| Change a sibling many times, then read the state inside a kept widget | 1 |
| Change an atom that only a widget deep inside a kept one reads | 2 |
| Give a widget the same props but a callback that captured a new value, then press | An old closure runs |
| Turn a screen reader on and off, and compare what it sees | 4 |
| Resize the window, move a widget from a row to a column, change the theme | 5, 7, 8 |
| Count the builds: a change of one card builds one card | It is right but keeps nothing |
| `random_use.rs`, each action once with keeping and once without: the screen must be the same | What nobody thought of |

The last one matters most. The worst failure here is not a crash. It is a screen that quietly shows something old.

## Risks

| Risk | Answer |
|---|---|
| Comparing and copying props costs more than a small widget | Step 5 measures it. If so, keep only widgets with more than a few elements inside |
| Large props, such as a `Vec` with 10,000 items, are copied and compared each time | Measure. The advice is to read the atom inside the widget |
| Few real widgets have a settled size | Count them in the examples in step 3. If most do not, content-sized caching in GPUI comes first |
| GPUI changes how cached views work | The version is pinned, and only `mount.rs` knows about them |

**What would change this decision:** step 1 misses its number, or most widgets in real apps have a size that follows
from their content. Then the work belongs in GPUI first.
