# Draft: let cached views size themselves from their content

Status: draft, not posted. Target: a Discussion in `zed-industries/gpui`, before any code.
Written against GPUI `main` after #648 (18 Dec 2026).

> Before posting: check each claim marked (verify) on current `main`, fill in the measurements, and
> rewrite this in your own words. GPUI's contributing guide expects a person who understands the work,
> and does not allow agents to hold the conversation.

## Why does this matter?

When one view changes, a GPUI window renders again from the root and rebuilds every view that is not
cached. A counter inside a list of 1,000 rows costs 1,000 rows.

`Entity::cached` avoids that, and since #648 a clean cached view is also reused when its parent renders
again. The author measured 84% fewer instructions for a leaf change in a dense tree. But few views can
use it:

- `cached(style)` needs a definite size. A reused view is not rendered, so it cannot be measured.
- Most views do not know their size: a wrapping message, a form, a card, a settings row.
- Those views must stay uncached, so they and everything uncached inside them are rebuilt every frame.
- Giving one a wrong size clips it or leaves a gap, so a framework cannot turn caching on for its users.

#648 plans to deprecate `Entity::cached(style)` and turn caching on by default. Caching by default seems
to need an answer for content-sized views first. This proposal is that answer.

**Evidence to add:** one item changing among 100, 1,000 and 5,000, uncached against cached, on `main`.

**Prior art.** React skips a component when its props are equal, and the browser keeps its layout. Flutter
keeps a render tree, and a child whose size did not change does not lay out its parent. Both keep
layout between frames. GPUI already does so too: the layout engine keeps Taffy nodes and their cached
sizes. It only loses them for a view that is not rendered.

**Why in GPUI?** The layout nodes, frame records and dirty views are private to GPUI. A library cannot do
this from outside.

## What is it?

**Feature.** A cached view may leave out its size. GPUI then uses the layout it kept from the last render.

**Purpose.** Changing one view should cost that view and the path above it, not the whole window.

**Usage** (the name is open):

```rust
// Today: only works when the size is known.
div().child(row.cached(StyleRefinement::default().w_full().h(px(40.))))

// Proposed: the row is as tall as its content.
div().child(message.cached_auto())
```

**How it works**

1. *Render.* As for an uncached view. GPUI also remembers the root layout node of the view.
2. *Next frame, the view is clean.* At `request_layout`, GPUI does not render it. It hands the kept layout
   node to the parent and marks that node and those below it as still in use.
3. *Taffy lays out the parent.* For the same constraints it answers from its cache. For new ones, such as
   a narrower window, it lays out the kept nodes, whose text can still be measured. No render is needed.
4. *Prepaint.* The bounds are now known, and the existing check decides. Same bounds, mask and text style:
   reuse the frame record. Otherwise render the view into those bounds, as `cached` does today.

**When a view cannot be reused at layout:** it was notified, the window is refreshing, or the inherited
text style or rem size changed. These are known before layout. It then renders as an uncached view does.

**What it costs.** Kept layout nodes stay in memory (they already do between frames), plus one node id per
view. A clean sibling costs one record attach instead of a rebuild of its content.

### Decisions

| Choice | Instead of | Why |
|---|---|---|
| Keep the layout nodes | Remember the last size | A remembered size is wrong as soon as the width changes |
| Skip by "was it notified" | Compare element trees, as React does | Comparing needs both trees built, and that build is the cost to avoid |
| Opt-in at first | On for every view | A view changed without `notify` is redrawn by luck today, and would go stale |
| Ancestors still render | Redraw only the changed view | #648 already plans "rootless redraws". This stays small and helps it |

### How it helps rootless redraws later

To redraw a changed view without its ancestors, GPUI must know that nothing around it moved. With kept
layout nodes it can lay out the changed view and compare: same size, so the ancestors' records stay valid;
different size, so go up to the nearest ancestor whose size holds. That is a separate proposal.

## What else does this affect?

- **API compatibility.** Additive. `cached(style)` and uncached views do not change.
- **Correctness.** A view that reads changing state without observing it can go stale. That is already the
  rule for `cached`, but more views would now meet it. A debug mode could render reused views too, and
  report any that differ.
- **Input and focus.** Uses the replay from #648. Window-wide refreshes on focus and hover still turn all
  caching off, so #884 matters as much as this.
- **Accessibility.** Caching is off while a screen reader is active (#200), so its users gain nothing yet.
- **Scrolling.** A view that only moved still misses on its bounds (#225). This does not change that.
- **Performance risk.** Views that change every frame pay for bookkeeping. #648 measured +1.7% for a full
  refresh. The target here is no more than 2% on top.
- **Testing.** Compare every frame with an uncached render of the same state, over random notify, resize,
  reorder, focus and theme changes. Benchmarks: leaf change, header change, all change, resize.

## Questions for the maintainers

1. Do you want this as a step towards caching by default, or is another plan for content-sized views under way?
2. Frame records already store layout scopes. Can they own the kept nodes? (verify)
3. Some measure functions render while measuring, such as list items. Should such a view always miss?
4. If layout is reused but the bounds changed, step 4 lays the view out as a root. Are margins and
   percentages on its root node then handled the same way? (verify)
5. Should this be `cached_auto()`, or `cached` with an optional style?

## Ship it

1. Agree here on the approach.
2. Add the benchmarks and the frame comparison test. No behaviour change.
3. Reuse layout for clean views behind the opt-in.
4. Try it on Zed panels and on one outside framework. RustyUI offers to be that one.
5. Decide on caching by default with those numbers.

## Related

#648 (frame records, merged) · #505 and #884 (focus and pointer refreshes) · #225 (moved views) ·
#200 (accessibility of cached views) · xgpui #425 (retained subtrees)
