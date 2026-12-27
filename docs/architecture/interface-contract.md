# Interface contract

Rev: 3 | Updated: 2026-12-26 | Serves: `rules/alpha.md`

`docs/api.md` is the source for state, hooks, `#[widget]`, `f!`, styling and `each`/`when`. This file adds
exact widget signatures and the layout of the code.

## Crates

| Crate | Path | Holds |
|---|---|---|
| `rustyui` | `crates/rustyui` | Everything an app uses |
| `rustyui-macros` | `crates/rustyui-macros` | `#[widget]`, `#[hook]`, `f!` |

Pinned: `gpui = "=0.3.0"`, `gpui_platform = "=0.3.0"` (opens real windows), `gpui-base = "=1.1.0"`. Version `0.1.0-alpha.2`, `publish = false` until the owner
picks a crate name (`rustyui` is taken on crates.io). Licence: the one in `LICENSE`.

## Files in `crates/rustyui/src`

| File | Holds |
|---|---|
| `lib.rs` | Module list, `prelude` |
| `runtime.rs` | Value store, tracking, flush. No widget code |
| `mount.rs` | Puts widgets on screen and keeps their identity |
| `effects.rs` | Effects, clean-ups and tasks |
| `state.rs` | `State`, `Atom`, `Derived`, `Bind`, `Callback`, `Read`, `Write` |
| `hooks.rs` | `use_*`, `on_cleanup`, `spawn`, `sleep`, `Resource` |
| `view.rs` | `View`, `AnyView`, `Children`, `IntoChildren`, `IntoText`, `each`, `when`, `raw` |
| `style.rs` | `Style`, `Length`, `Color` |
| `theme.rs` | `Theme`, `THEME` |
| `app.rs` | `app(name)`, window root |
| `widgets/<file>.rs` | One file per group, listed below |

## Widgets

`T` is `Clone + PartialEq + 'static`. "text" means `impl IntoText<K>`. "bind" means `impl Into<Bind<..>>`, so a
`State`, an atom or a bound field works. Every control has `.disabled(bool)`.

The type that each function returns, such as `Button` or `Select`, is exported from the crate root, so that rustdoc
lists its methods. Apps do not need to name it, so it is not in the prelude.

| File | Signature | Optional methods and behaviour |
|---|---|---|
| `layout.rs` | `column(children)`, `row(children)` | `Style` methods |
| | `stack(children)` | Layers on top of each other. The last child is on top |
| | `scroll(children)` | Vertical. `.horizontal()`, `.label(text)` for screen readers. Needs a bounded size from its parent or `Style`. The wheel moves only the innermost scroll area until that reaches its end. In something that scrolls up and down (`scroll`, `list`, `dialog`), the plain wheel passes over a horizontal one and Shift turns it sideways |
| | `spacer()` | Takes the free space |
| | `divider()` | `.vertical()` |
| `text.rs` | `text(text)`, `heading1..6(text)` | `Style` methods |
| `media.rs` | `image(src, description text)`, `decorative_image(src)` | `Style` methods. `src` is a file path. A web address stops with a message: not in the alpha |
| | `icon(name)` | `.size()`, `.color()`. Hidden from screen readers. An unknown name stops and lists the valid ones |
| | `spinner()` | `.label(text)`, default "Loading" |
| `button.rs` | `button(text)` | `.on_press(f)`, `.primary()`, `.danger()`. Secondary by default |
| | `icon_button(icon name, name text)` | `.on_press(f)`, `.primary()`, `.danger()` |
| | `link(text, address)` | Opens the address if it is `http`, `https` or `mailto` (case and surrounding spaces ignored). A `mailto` address whose query has an `attach` or `attachment` key (any case, percent-encoded names too) is refused. A refused address is logged with `{:?}` and does nothing. `.on_press(f)` replaces opening |
| `text_field.rs` | `text_field(label text, bind String)` | `.placeholder(text)`, `.password()`, `.hide_label()`, `.on_submit(f)`. The arrow keys, Page Up, Page Down, Home and End never scroll what is around a field |
| | `text_area(label text, bind String)` | `.placeholder(text)`, `.rows(n)`, `.hide_label()` |
| `toggle.rs` | `checkbox(label text, bind bool)`, `switch(label text, bind bool)` | |
| `choice.rs` | `select(label text, bind T, options)` | `options` is `IntoIterator<Item = (T, text)>`. `.placeholder(text)`, `.hide_label()`. Nothing behind the open options scrolls |
| | `radio_group(label text, bind T, options)` | `.hide_label()` |
| `dialog.rs` | `dialog(bind bool, title text, children)` | Drawn over the window from wherever it is placed. Closes on Escape and on a press outside. Scrolls with the wheel and the keys, with a thin scrollbar, when it does not fit the window. Nothing behind it scrolls |
| `feedback.rs` | `tooltip(text, child)` | Appears on hover and on keyboard focus |
| | `toast(text)`, `toast_error(text)` | Called from an event. Leaves after 4 seconds; at most 3 show at once. Announced to screen readers |
| `list.rs` | `list(items, key, view)` | Same arguments as `each`. `Style` methods, `.label(text)` for screen readers. Rows may differ in height. Tab goes on to the next row also when it does not show yet. With no bounded height it is 120 pixels tall. A row's own `use_state` is dropped when it scrolls away, except in the row that has the keyboard, also through a dialog of that row: keep lasting state in the item or an atom |
| `tabs.rs` | `tabs(name text, bind usize, (tab(text, \|\| view), ...))` | Arrow keys move between tabs. Only the open panel is built, so its own state resets when it is reopened. An index past the end shows the last tab |

Icon names: check, x, plus, minus, search, menu, settings, trash, edit, info, warning, sun, moon,
chevron_up, chevron_down, chevron_left, chevron_right. Drawn for this project, embedded in the binary.

## Theme

`THEME: Atom<Theme>`. `Theme::light()` (default) and `Theme::dark()`. Public `Color` fields: `background`,
`surface`, `text`, `muted_text`, `border`, `primary`, `on_primary`, `danger`, `on_danger`, `focus`; plus
`radius` in pixels. Colour methods accept `0xRRGGBB` or a `Color`, so `.color(THEME.get().primary)` works.
Built-in widgets read `THEME` when drawn. The runtime also passes it to `gpui-base`.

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
