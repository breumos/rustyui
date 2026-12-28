# Interface contract

Rev: 6 | Updated: 2026-12-28 | Serves: `rules/alpha.md`

`docs/api.md` is the source for state, hooks, `#[widget]`, `f!`, styling and `each`/`when`. This file adds
exact widget signatures and the layout of the code.

## Crates

| Crate | Path | Holds |
|---|---|---|
| `rustyui` | `crates/rustyui` | Everything an app uses |
| `rustyui-macros` | `crates/rustyui-macros` | `#[widget]`, `#[hook]`, `f!` |

Pinned: `gpui = "=0.3.0"`, `gpui_platform = "=0.3.0"` (opens real windows), `gpui-base = "=1.1.0"`. Version `0.1.0-alpha.4`, `publish = false` until the owner
picks a crate name (`rustyui` is taken on crates.io). Licence: the one in `LICENSE`.

## Files in `crates/rustyui/src`

| File | Holds |
|---|---|
| `lib.rs` | Module list, `prelude` |
| `runtime.rs` | Value store, tracking, flush. No widget code |
| `mount.rs` | Puts widgets on screen and keeps their identity. A widget's identity is a `Key(u64, u64)`, a number made from its place and its `each` key, not a GPUI element id |
| `effects.rs` | Effects, clean-ups and tasks |
| `state.rs` | `State`, `Atom`, `Derived`, `Bind`, `Callback`, `Read`, `Write` |
| `hooks.rs` | `use_*`, `on_cleanup`, `spawn`, `sleep`, `Resource` |
| `view.rs` | `View`, `AnyView`, `Children`, `IntoChildren`, `IntoText`, `each`, `when`, `raw` |
| `style/` | The styling API, one file per group: `mod.rs` (`Style`, `Look`, `look()`, `style_if`), `values.rs` (`Length`, `Color`, `ColorToken`, `Background`, gradients), `layout.rs` (`LayoutStyle`, `Align`, `Justify`), `boxes.rs` (`BoxStyle`, `Shadow`, `Cursor`, `Fit`), `words.rs` (`WordStyle`), `states.rs` (`StateStyle`) |
| `theme.rs` | `Theme`, `THEME` |
| `app.rs` | `app(name)`, window root |
| `widgets/<file>.rs` | One file per group, listed below, and helpers that are not widgets: `frame.rs` (the box of a layout, drawn as one element), `face.rs` (the parts of a button: label, icon and the like), `shared.rs`, `cover.rs` |

## Widgets

`T` is `Clone + PartialEq + 'static`. "text" means `impl IntoText<K>`. "bind" means `impl Into<Bind<..>>`, so a
`State`, an atom or a bound field works. Every control has `.disabled(bool)`.

The type that each function returns, such as `Button` or `Select`, is exported from the crate root, so that rustdoc
lists its methods. Apps do not need to name it, so it is not in the prelude,
except `Text` and `Look`, which a helper function of an app names.

| File | Signature | Optional methods and behaviour |
|---|---|---|
| `layout.rs` | `column(children)`, `row(children)` | `Style` methods, `.align(Align)`, `.justify(Justify)`, `.wrap()` |
| `grid.rs` | `grid(children)` | `Style` methods, `.columns(n)` (equal columns, default 1), `.rows(n)` (shares the height, so it needs one). Children fill left to right. `.column_span`, `.column_span_full`, `.column_start`, `.row_span`, `.row_start` on any child |
| `container.rs` | `container(\|size: Size\| view)` | `Style` methods. Fills its parent, builds its content by the room it gets (`Size { width, height }`, pixels), inside its padding and border. The content cannot size it. State inside is kept |
| | `stack(children)` | Layers on top of each other. The last child is on top, and the first one sets the size. `Style` methods; `.align`, `.justify`, `.wrap` and `.center` do nothing |
| | `scroll(children)` | Vertical. `Style` methods, no `.align`, `.justify` or `.wrap`. `.horizontal()`, `.label(text)` for screen readers. Needs a bounded size from its parent or `Style`. The wheel moves only the innermost scroll area until that reaches its end. In something that scrolls up and down (`scroll`, `list`, `dialog`), the plain wheel passes over a horizontal one and Shift turns it sideways |
| | `spacer()` | Takes the free space |
| | `divider()` | `.vertical()` |
| `text.rs` | `text(text)`, `heading1..6(text)` | `Style` methods, `.max_lines(usize)`: at least 1, ends in an ellipsis, screen readers get all of it |
| `media.rs` | `image(src, description text)`, `decorative_image(src)` | `Style` methods. `src` is a file path. A web address stops with a message: not in the alpha |
| | `icon(name)` | `.size(Length)`, `.color(Color)`. No other `Style` methods. Hidden from screen readers. An unknown name stops and lists the valid ones |
| | `spinner()` | `.label(text)`, default "Loading" |
| `button.rs` | `button(text)` | `.on_press(f)`, `.primary()`, `.danger()`, `.small()`, `.large()`, `.width(Length)`, `.grow()`. Secondary by default. Heights 24, 32 (default) and 40 pixels, see Control sizes |
| | `icon_button(icon name, name text)` | `.on_press(f)`, `.primary()`, `.danger()`, `.small()`, `.large()`, `.width(Length)`, `.grow()` |
| | `link(text, address)` | Opens the address if it is `http`, `https` or `mailto` (case and surrounding spaces ignored). A `mailto` address whose query has an `attach` or `attachment` key (any case, percent-encoded names too) is refused. A refused address is logged with `{:?}` and does nothing. `.on_press(f)` replaces opening |
| `pressable.rs` | `pressable(name text, child)` | Any content as one button. `.on_press(f)`, `.disabled(bool)`, `.hover(\|it\| ...)`, `.active(\|it\| ...)`, and the `Style` methods. See Pressable |
| `text_field.rs` | `text_field(label text, bind String)` | `.placeholder(text)`, `.password()`, `.hide_label()`, `.on_submit(f)`, `.width(Length)`, `.grow()`. The arrow keys, Page Up, Page Down, Home and End never scroll what is around a field |
| | `text_area(label text, bind String)` | `.placeholder(text)`, `.rows(n)`, `.hide_label()`, `.width(Length)`, `.grow()` |
| `toggle.rs` | `checkbox(label text, bind bool)`, `switch(label text, bind bool)` | `.hide_label()` |
| `choice.rs` | `select(label text, bind T, options)` | `options` is `IntoIterator<Item = (T, text)>`. `.placeholder(text)`, `.hide_label()`, `.width(Length)`, `.grow()`. Nothing behind the open options scrolls |
| | `radio_group(label text, bind T, options)` | `.hide_label()` |
| `dialog.rs` | `dialog(bind bool, title text, children)` | Drawn over the window from wherever it is placed. Closes on Escape and on a press outside. Scrolls with the wheel and the keys, with a thin scrollbar, when it does not fit the window. Nothing behind it scrolls |
| `feedback.rs` | `tooltip(text, child)` | Appears on hover and on keyboard focus |
| | `toast(text)`, `toast_error(text)` | Called from an event. Leaves after 4 seconds; at most 3 show at once. Announced to screen readers |
| `list.rs` | `list(items, key, view)` | Same arguments as `each`. `Style` methods, `.label(text)` for screen readers. Rows may differ in height. Tab goes on to the next row also when it does not show yet. With no bounded height it is 120 pixels tall, or its `max_height` if that is less; `min_height` takes the place of those 120 pixels. A row's own `use_state` is dropped when it scrolls away, except in the row that has the keyboard, also through a dialog of that row: keep lasting state in the item or an atom |
| `tabs.rs` | `tabs(name text, bind usize, (tab(text, \|\| view), ...))` | Arrow keys move between tabs. Only the open panel is built, so its own state resets when it is reopened. An index past the end shows the last tab |

Icon names: check, x, plus, minus, search, menu, settings, trash, edit, info, warning, sun, moon,
chevron_up, chevron_down, chevron_left, chevron_right. Drawn for this project, embedded in the binary.

## Control sizes

The heights of controls are for a `text_size` of 14 or less. A larger `text_size` makes them taller in step.

`.grow()` on `button`, `icon_button`, `text_field`, `text_area` and `select` takes the free room of a row, also
through a `tooltip` directly around the control. Outside a row it takes only the width, if the control has none of its
own. The height stays. With a width too, a row treats it as CSS `flex-grow` with a `width`: the control starts there,
and shrinks when the row is tight. A button of a set size wraps a label that does not fit, and grows taller to show
every line: its height is the least it can be.

## Pressable

```rust
pub fn pressable<Kind>(name: impl IntoText<Kind>, child: impl View) -> Pressable;

impl Pressable {
    pub fn on_press(self, f: impl Fn() + 'static) -> Self;
    pub fn disabled(self, disabled: bool) -> Self;
    pub fn hover(self, style: impl FnOnce(Look) -> Look) -> Self;
    pub fn active(self, style: impl FnOnce(Look) -> Look) -> Self;
    pub fn focus_visible(self, style: impl FnOnce(Look) -> Look) -> Self;
}
```

- A click, Enter or Space presses it. Tab reaches it. Disabled, it ignores both and is skipped by Tab.
- A `Look` takes every style method. `hover` and `active` change only what the look sets.
  `active` goes over `hover`. Look values that change the size move the layout, so use colours, shadow and opacity for a
  press. `focus_visible` replaces the built-in focus ring, unless it changes nothing that can be seen.
- There is no default hover look. The only looks of its own are the pointer cursor, rounded corners (`radius`), the
  focus ring and fading while disabled. The hover look does not show while the keyboard is in use.
- Screen readers say `name`. The content is not announced separately.
- Do not put a control inside.
- It is laid out as a column. It has the `Style` methods, and no `align`, `justify` or `wrap`.

## Style methods

`Style` is implemented by `Layout` (`column`, `row`, `stack`), `Scroll`, `List`, `Text` (and headings), `Image`, `Pressable`, `Grid`, `Container` and `Look`. The
other controls do not implement it. Its methods are in five traits, `LayoutStyle`, `BoxStyle`, `WordStyle`, `StateStyle` and `MotionStyle`, each
implemented for every `Style`, and all in the prelude. `Length` comes from `i32`, `f32` or `f64` pixels. `Color` comes from a `u32` as `0xRRGGBB`, or
`Color::new(0xRRGGBB)`. Below, `n`, `width` and the like are `impl Into<Length>`, and `color` is
`impl Into<Color>`.

| Trait | Methods |
|---|---|
| `LayoutStyle` | `.gap`, `.padding`, `.padding_x`, `.padding_y`, `.padding_top`, `.padding_bottom`, `.padding_left`, `.padding_right`, `.width`, `.height`, `.min_width`, `.max_width`, `.min_height`, `.max_height`, `.grow`, `.grow_by(f32)`, `.shrink(f32)`, `.basis`, `.align_self(Align)`, `.aspect_ratio(f32)`, `.overflow_hidden`, `.overflow_x_hidden`, `.overflow_y_hidden`, `.absolute`, `.top`, `.right`, `.bottom`, `.left`, `.inset`, `.z_index(u16)`, `.column_span(u16)`, `.column_span_full`, `.column_start(i16)`, `.row_span(u16)`, `.row_start(i16)`, `.center` |
| `BoxStyle` | `.background(impl Into<Background>)`, `.border`, `.border_top`, `.border_right`, `.border_bottom`, `.border_left`, `.border_dashed`, `.radius`, `.radius_top`, `.radius_bottom`, `.radius_left`, `.radius_right`, `.radius_top_left`, `.radius_top_right`, `.radius_bottom_left`, `.radius_bottom_right`, `.radius_full`, `.shadow(impl Into<Shadows>)`, `.opacity(f32)`, `.cursor(Cursor)` |
| `WordStyle` | `.color`, `.size`, `.bold`, `.weight(u16)`, `.italic`, `.underline`, `.strikethrough`, `.text_align(Align)`, `.line_height(f32)`, `.nowrap`, `.truncate`, `.font(name)` |
| `StateStyle` | `.hover`, `.active`, `.group`, `.group_hover`, `.group_active`. The closures take a `Look` and return one |
| `MotionStyle` | `.transition(impl Into<Motion>)`, `.animate(Keyframes)`. Both return the widget |
| `Style` | `.look(Look)`, `.style_if(bool, \|it\| ...)` |

`Look` also has `.border_color(color)`. `Length` is a number of pixels, `percent(n)`, `FULL`, `rem(n)` or `AUTO`. `Color` is `0xRRGGBB`,
`rgba(0xRRGGBBAA)`, `Color::new`, `TRANSPARENT`, `BLACK` or `WHITE`. `Background` is a colour or `linear_gradient(degrees, from, to)`.
`ColorToken` is `color_token(light, dark)`, with `.get()`.
`Align` is `Start`, `Center`, `End`, `Stretch` or `Baseline` (a row only). `Justify` is `Start`, `Center`, `End`, `Between`, `Around` or
`Evenly`. `Shadow` is `Small`, `Medium`, `Large`, or `Shadow::new(x, y, blur, color)` with `.spread(n)` and `.inset()`; a shadow
list is an array or `Vec`, and the last shadow is on top. `Cursor` is `Default`, `Pointer`, `Text`, `Grab`, `Grabbing`, `NotAllowed`,
`Crosshair`, `ResizeX` or `ResizeY`. `Fit` (images, `.object_fit`) is `Cover`, `Contain`, `Fill`, `ScaleDown` or `None`. `Cursor` and
`Fit` are `#[non_exhaustive]`.

- Motion types, all in the prelude except `Motion`, which is `rustyui::Motion`: `Ease` is `In`, `Out`, `InOut` (default),
  `Linear` or `Bezier(a, b, c, d)` (`a` and `c` kept between 0 and 1). `motion(ms)` makes a `Motion` with `.ease(Ease)` and
  `.delay(ms)`; a `u32` is a `Motion` of that many milliseconds. `keyframes(ms)` makes `Keyframes` with `.at(percent, |it| ..)`
  (0 to 100), `.repeat()`, `.times(n)` (at least 1), `.alternate()`, `.ease(Ease)` and `.delay(ms)`. `Keyframes::pulse()` and
  `Keyframes::fade_in()` are ready ones. `app(..).reduce_motion(bool)` stops all motion.
- `.transition` is for the widget itself and does nothing inside a `Look`. It moves colours, gradient to gradient, opacity, lengths
  in pixels and shadows of equal count; `AUTO`, `percent`, `rem` and the rest switch at once. A change on the way starts from what
  shows. What appears is there at once. Keyframes start when the widget appears or gets them, restart when their time or
  percentages change, and go over all other looks. A running motion asks for a frame each time (`request_animation_frame`), an
  idle app asks for none; `TestApp::advance` delivers one frame.
- A later call wins over an earlier one, also `padding` over `padding_left`. `.look(..)` counts as one call.
- A box has a colour for each side, but only `column`, `row`, `grid` and `text` show them. On other widgets the first
  colour set is used for all sides. `.border(..)` resets the side colours. `Look::border_color` sets the colour of
  every side and keeps the width.
- There is no margin. `gap` does that.
- `max_height` does not clip. `opacity` is kept between 0 and 1.
- `z_index` is on every widget and orders the children of one parent, which prepaints and paints them in that order (`order.rs`). Nothing is deferred, so clipping, opacity, groups and clicks work as without it. Tab keeps the written order. Screen readers get the drawn order. Dialogs, menus, tooltips and toasts stay above it. A look can set it, keyframes cannot. The root of a list row has no siblings, so it does nothing there.
- With a pointer that stands still, a widget or a group that layout takes from under it gets its `hover` back at most once, until the pointer does something (`Tracker::catch_up`). So no look can make the window draw without an end.
- `width` and `height` in pixels do not shrink, a part of the parent does. With one of each, the side along the parent decides (`style/layout.rs`, `held`).
- A grid's columns are equal. A container's content cannot size the container.
- State order: `group_hover`, `hover`, `group_active`, `active`. The later wins, and only what a look sets changes.
  `button`, `icon_button` and `link` have `.hover`, `.active` and `.focus_visible`, and no other style method but
  `.width` and `.grow`.
- A look used in several places is a `Look` from a function, or a function `fn name<S: Style>(it: S) -> S`.

## Theme

`THEME: Atom<Theme>`. `Theme::light()` (default) and `Theme::dark()`. `Theme` is `Copy`, and all its fields are public.

| Type | Fields |
|---|---|
| `Color` | `background`, `surface`, `surface_hover`, `text`, `muted_text`, `border`, `primary`, `on_primary`, `danger`, `on_danger`, `success`, `on_success`, `warning`, `on_warning`, `focus` |
| `f32`, pixels | `radius`, `text_size` |
| `&'static str` | `font`. Empty means the system font |

`surface_hover` is behind a secondary button, an icon button or a tab under the pointer, unless `text` on it has a
contrast under 4.5 to 1: then a tint of `text` is. `checkbox`, `radio_group` and `select` do not use it.

No built-in widget uses `success`, `on_success`, `warning` or `on_warning`. Headings keep their own sizes, whatever
`text_size` is. Built-in widgets read `THEME` when drawn. The runtime also passes it to `gpui-base`.

## App

`app(name).size(width, height).run(root)`. `root` is `fn() -> impl View`. Default size 900 by 640.
`rustyui::testing` (feature `testing`) opens a root in a headless window for tests and offers click, scroll,
key, type and find-by-name. Built-in widget tests use it.

## Decisions

| Decision | Instead of | Why |
|---|---|---|
| Behaviour from `gpui-base` where it fits, our own look | Writing text editing, popups and focus traps | These are the hardest parts to get right, and it is already accessible |
| Labels are visible above fields, `.hide_label()` keeps them for screen readers | The label shown as a placeholder | A placeholder disappears when typing starts |
| Icon names are strings | An enum | The final design uses `icon_button("x", "Close")` |
| No `window.refresh()` workarounds | Isolating presses ourselves | GPUI PR 884 fixes it upstream (U-02) |
| Images from files only | Images from the web | GPUI ships no HTTP client, so it needs another dependency. Later |
