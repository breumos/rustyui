# RustyUI API

Status: final design, built in `0.1.0-alpha.4`. [Styling](#styling) is new in it: values, looks, grid,
container, position and states. [Control sizes](#control-sizes),
[`pressable`](#pressable-a-box-you-can-press) and the full [theme](#theme) came in `0.1.0-alpha.3`. Exact widget
signatures: `docs/architecture/interface-contract.md`.

For developers who know TypeScript and a component library such as React, and who are new to Rust or GPUI.

```rust
use rustyui::prelude::*;

#[widget]
fn counter(start: i32) -> impl View {
    let count = use_state(start);

    column((
        text(f!("Count: {count}")),
        button("Add").on_press(move || count.update(|n| *n += 1)),
        button("Reset").on_press(move || count.set(start)),
    ))
    .gap(8)
}
```

## Rules of the design

1. **A widget is a function.** Yours and ours are written and called the same way.
2. **Two kinds of state.** `use_state` for a widget and its children, `atom` for the whole app.
3. **Reading subscribes.** A widget that reads a value redraws when it changes.
4. **No GPUI in app code.** There is no context argument, entity, element ID or notify call.
5. **No performance controls.** There is no `memo` wrapper or redraw boundary. Redraw speed is GPUI's job.
6. **Mistakes stop early,** at compile time where Rust allows it and otherwise with a message that says what to do.

## If you know React

| React and Jotai | RustyUI |
|---|---|
| `function Card({ title })` | `#[widget] fn card(title: String)` |
| `<Card title="Hi" />` | `card("Hi")` |
| `<Card subtitle="x" />`, optional prop | `card("Hi").subtitle("x")` |
| `<div className="flex flex-col">` | `column((...))` |
| `const [n, setN] = useState(0)` | `let n = use_state(0);` |
| `n`, `setN(5)`, `setN(n => n + 1)` | `n.get()`, `n.set(5)`, `n.update(\|n\| *n += 1)` |
| `` `Hi ${user.name}` `` | `f!("Hi {user.name}")` |
| `{open && <Panel />}` | `when(open.get(), \|\| panel())` |
| `items.map(i => <Row key={i.id} />)` | `each(items, \|i\| i.id, \|i\| row_view(i))` |
| `useMemo(() => f(x), [x])` | `use_memo(x, \|x\| f(x))` |
| `useDeferredValue(query)` | `use_later(query)` |
| `useEffect(() => { ...; return stop }, [x])` | `use_effect(x, \|x\| { ...; on_cleanup(stop) })` |
| `useQuery(id, fetchUser)` | `use_resource(id, fetch_user)` |
| `atom(0)`, derived atom | `atom(\|\| 0)`, `derived(\|\| ...)` |
| Context provider | None. Pass `State<T>`, or use an atom |
| `style={{ padding: 16 }}`, `className` | `.padding(16)`. See [Styling](#styling) |

Two bits of Rust to learn: event handlers start with `move ||`, and `*n` means "the value inside `n`".

State, atoms and callback props can be copied freely, so they work in any number of closures without
`.clone()`. Other values, such as a `String` prop, still need `.clone()` when two closures use them.

## Widgets you write

A widget with no state and no optional props is a plain function:

```rust
fn price_tag(name: &str, price: i32) -> impl View {
    row((text(name), text(("$", price))))
}
```

The `&str` form takes text written in the code. For text you build with `f!`, take a `String`.

Add `#[widget]` when it has its own state or optional props. The attribute gives each copy its own state
and turns `#[prop]` parameters into methods.

```rust
#[widget]
fn card(
    title: String,                        // required, passed in order
    children: Children,
    #[prop] subtitle: Option<String>,     // optional, set with .subtitle("...")
    #[prop(default = 16)] inset: i32,     // optional with a default
    #[prop] on_close: Callback,           // optional event, does nothing if not set
) -> impl View {
    column((
        row((text(title).bold(), icon_button("x", "Close").on_press(on_close))),
        subtitle.map(|s| text(s).color(0x888888)),
        children,
    ))
    .padding(inset)
}

card("Billing", (text("Visa ending 4242"), button("Change")))
    .subtitle("Monthly")
    .on_close(move || open.set(false))
```

- `String` props accept `"text"`, a number, or a group such as `("Order ", id)`.
- `Callback<T>` is an event with a value. Inside the widget it is an ordinary function: `on_change(5)`.
- Pass one child as it is, and several in parentheses: `column(text("Hi"))`, `column((text("Hi"), button("OK")))`.
  One group holds up to 20 children. Use `each` or a nested group for more.
- A child can be a widget, a string, an `Option`, `each(...)`, or `children` passed along.
- The key of an item in `each` and `list` can be a number, a text, a group of them, or any type with `#[derive(Hash)]`.
  A float cannot be a key.
- Branches that return different widgets end in `.view()`:

```rust
match use_resource(id, fetch_user) {
    Resource::Loading      => spinner().view(),
    Resource::Ready(user)  => profile(user).view(),
    Resource::Failed(text) => error_box(text).view(),
}
```

## Text with values

`f!` works like a TypeScript template literal. Any expression can go between the braces.

```rust
text(f!("Count: {count}"))                       // state, atoms and derived values need no .get()
text(f!("Hi {user.name}, page {page + 1}"))
button(f!("Delete {items.len()} items"))
text(f!("Total: ${price:.2}"))                   // $4.50: a plain dollar sign, then two decimals
text(f!(r#"Tags: {tags.join(", ")}"#))           // r#"..."# when the text contains quotes
```

It returns a `String`, so it works anywhere text does. Write `{{` and `}}` to show braces.

Without `f!`, pass the pieces as a group and they are joined:

```rust
text(("Count: ", count))
button(("Delete ", items.len(), " items"))
card(("Order ", order.id), children)             // your own String props too
```

A group holds up to 12 pieces. Use it for short labels, and `f!` for longer sentences or decimals.

## State

### `use_state`: a widget and its children

```rust
let name = use_state(String::new());

name.get();                    // a copy
name.with(|n| n.len());        // look without copying
name.set("Ann".to_string());   // redraws only if the value is different
name.update(|n| n.push('!'));  // change in place
```

To share it, pass it: `fn toolbar(doc: State<Doc>)`. The child can read and change it.

### `bind`: connect an input to one field

```rust
let form = use_state(SignUp::default());

column((
    text_field("Name", form.bind(|f| &mut f.name)),
    checkbox("I agree", form.bind(|f| &mut f.agreed)),
))
```

An input accepts a whole `State<T>`, an atom or a bound field.

### `atom` and `derived`: the whole app

```rust
static CART: Atom<Vec<Item>> = atom(|| vec![]);
static TOTAL: Derived<u32> = derived(|| CART.with(|items| items.iter().map(|i| i.price).sum()));

CART.update(|items| items.push(item));     // from any event, or in main() before the app runs
text(f!("Total: {TOTAL}"))    // in any widget
```

`derived` finds its own dependencies. It recalculates once per event, however many inputs changed, and
redraws nothing if the result is the same. It has no `set`.

A widget that needs only a part of a value reads it with `select`. It is then drawn again when that
part changes, and not at each change of the value:

```rust
let name = USER.select(|user| user.name.clone());
```

It works on atoms, state and derived values, and the closure can capture, as in
`TODOS.select(move |todos| todos.get(index).cloned())`. Use `get(index)` there and not `[index]`: the
closure also runs after a change, when the item may be gone.

Always declare both as `static`. Each use of a `const` would be a value of its own, so calling `get`
or `set` on one does not compile. Printing one with `f!("{COUNT}")` compiles, but stops with a message
that says to use `static`.

### Which one?

| The value is used by | Use |
|---|---|
| One widget | `use_state` |
| A widget and its children | `use_state`, passed as a prop |
| Distant parts of the app: theme, user, cart | `atom` |
| Something calculated from atoms | `derived` |
| A part of a large value, in one widget | `.select(..)` |
| Something loaded | `use_resource` |

Atoms are shared by the whole app, which has one window in the alpha.

## Work outside drawing

```rust
let user = use_resource(id, fetch_user);   // Loading, Ready(T) or Failed(String)

use_effect(room, |room| {                  // after drawing, when `room` changes
    let chat = connect(room);
    on_cleanup(move || chat.close());      // before the next run, on removal, or when its `if` turns false
});

button("Save").on_press(move || spawn(async move {
    saving.set(true);
    save(doc.get()).await;
    saving.set(false);                     // safe even if this widget is gone
}));
```

`use_later(value)` gives a value a moment later than it changes, like `useDeferredValue` in React. Use it where
slow work on what someone types holds up the typing:

```rust
let slow_query = use_later(query.get());              // the old value, until the typing pauses
let found = use_memo(slow_query, |query| search(query));
```

The letters show first, and the search runs when the value stays the same for 50 milliseconds, or after 250 while it
keeps changing. It is never needed: without it the app shows the same. It cannot interrupt the work once it runs,
so work that takes longer than a few frames belongs in another thread.

`use_memo`, `use_effect` and `use_resource` take a function that cannot capture variables. Everything it
needs goes through the first argument, so a forgotten variable is a compile error.

An atom needs no variable, so it can be read inside. `use_memo` follows the atoms and state it reads.
`use_effect` and `use_resource` do not: pass a value as the first argument to run again when it changes.

Atoms and state only work on the thread of the app. Do slow work in `std::thread::spawn`, and set the
result from `spawn`. A task keeps the state of the widget it was started from and of the widgets around it, and so
does every task that it starts. It also keeps the state of other widgets that are removed while it runs. Repeat
something with a new task each time instead of a loop that never ends, so that the state of those others is freed.

## Custom hooks

```rust
#[hook]
fn use_toggle(first: bool) -> (State<bool>, impl Fn() + Copy + 'static) {
    let on = use_state(first);
    (on, move || on.toggle())
}

let (open, toggle_open) = use_toggle(false);
let (dark, toggle_dark) = use_toggle(true);
```

Hooks may be called inside an `if`. In a loop, make each item its own widget instead.

## Styling

A style is a method call, and a style is plain data. It works on `column`, `row`, `stack`, `scroll`, `list`, `text`,
headings, images, [`pressable`](#pressable-a-box-you-can-press), `grid` and `container`. A button, link or
icon button takes its look from the theme and has only a few methods of its own. An `icon` has `.size()` and `.color()`.
The names sound like Tailwind, but they are full words, so `.padding(16)` and not `p-4`.

```rust
fn invoice(paid: bool) -> impl View {
    column((
        row((heading3("Invoice 42"), text("$90.00").bold()))
            .justify(Justify::Between)
            .align(Align::Center),
        text("Due in 14 days").color(0x71717a),
    ))
    .gap(8)
    .padding(16)
    .width(320)
    .border(1, 0xe4e4e7)
    .radius(8)
    .shadow(Shadow::Small)
    .style_if(paid, |it| it.opacity(0.6))
}
```

### Values

| Value | How you write it |
|---|---|
| A length | A number is pixels: `.padding(16)`. Also `percent(50)`, `FULL` (100%), `rem(1.5)` and `AUTO` |
| A colour | `0xRRGGBB`, `rgba(0xRRGGBBAA)`, `Color::new(..)`, `color.alpha(0.5)`, `TRANSPARENT`, `BLACK`, `WHITE`, or a field of the theme |
| A background | Any colour, or `linear_gradient(90, from, to)`, with `.stops(10, 90)` to move the colour stops (percent). The angle is in degrees as in CSS: 0 is up, 90 is right, 180 is down |
| A colour for each theme | `static BRAND: ColorToken = color_token(0x2563eb, 0x60a5fa);`. `BRAND.get()` is the colour of the current theme, and a colour method takes the token itself |

`AUTO` works for sizes, offsets and `basis`. Borders, corners and the text size take no percent.

```rust
static BRAND: ColorToken = color_token(0x2563eb, 0x60a5fa);

fn banner() -> impl View {
    column(text("New").bold().color(WHITE))
        .padding(16)
        .width(percent(50))
        .background(linear_gradient(90, 0x2563eb, 0x7c3aed))
        .border(1, BRAND)
}
```

### Looks

A `Look` is a style without a widget. `look()` makes an empty one, you set values on it as on a widget, and
`.look(..)` gives it to any widget. It replaces a CSS class or a styled component. A later call wins, so the look
comes first and the exceptions after it.

```rust
fn card() -> Look {
    let theme = THEME.get();
    look()
        .padding(16)
        .radius(theme.radius)
        .border(1, theme.border)
        .shadow(Shadow::Small)
}

fn plan() -> impl View {
    column((text("Team plan"), button("Change")))
        .look(card())
        .gap(8)
        .padding(24) // the later call wins
}
```

`.style_if(condition, |it| ..)` applies a style only when the condition holds. A function
`fn panel<S: Style>(it: S) -> S` also works and takes anything with style methods.

### Layout

| Method | Does |
|---|---|
| `.gap(n)` | Space between children. There is no margin |
| `.padding(n)`, `.padding_x`, `.padding_y`, `.padding_top`, `.padding_bottom`, `.padding_left`, `.padding_right` | Space inside |
| `.width`, `.height`, `.min_width`, `.max_width`, `.min_height`, `.max_height` | Size. `max_*` does not clip |
| `.grow()`, `.grow_by(n)`, `.shrink(n)`, `.basis(len)` | Share of the free space, as `flex-grow`, `flex-shrink` and `flex-basis` |
| `.align(Align)`, `.justify(Justify)`, `.wrap()`, `.center()` | On `column` and `row`: place children across and along, and break lines |
| `.align_self(Align)` | Where this box stands across its parent |
| `.aspect_ratio(16. / 9.)` | Width over height, where one is known |
| `.overflow_hidden()`, `.overflow_x_hidden()`, `.overflow_y_hidden()` | Clip what is outside the box |
| `.absolute()` with `.top`, `.right`, `.bottom`, `.left`, `.inset` | Take the box out of the layout and put it against its parent |
| `.z_index(n)` | Draw above the children of the same parent with a lower index. Tab keeps the written order. Dialogs, menus, tooltips and toasts stay above every index. Works in a look such as `hover` too |

`Align` is `Start`, `Center`, `End`, `Stretch` and `Baseline` (in a row only). `Justify` is `Start`, `Center`, `End`,
`Between`, `Around` and `Evenly`. `justify` shows only where the layout is larger than its children.

```rust
fn photo() -> impl View {
    stack((
        image("photo.png", "A photo").width(240).height(160).object_fit(Fit::Cover),
        text("New").padding_x(8).background(BLACK.alpha(0.6)).color(WHITE)
            .absolute().top(8).right(8).z_index(1),
    ))
    .overflow_hidden()
    .radius(8)
}
```

### Grid

`grid(children)` has equal columns and fills them from left to right, then the next row. The default is one column.
`.columns(n)` sets the count, and `.rows(n)` shares the height of the grid, so the grid needs a `height`. A child
takes more room with `column_span(n)`, `column_span_full()`, `row_span(n)`, and starts at a place with
`column_start(n)` and `row_start(n)`. These count from 1, and a negative number counts from the end.

```rust
fn gallery(names: Vec<String>) -> impl View {
    grid((
        heading3("Photos").column_span_full(),
        each(names, |name| name.clone(), |name| text(name).padding(8).border(1, 0xe4e4e7)),
    ))
    .columns(3)
    .gap(8)
}
```

### Container

`container(|size| view)` builds its content by the room it gets, so a screen can show another layout when it is
narrow. `size.width` and `size.height` are in pixels. It fills its parent, and its content cannot make it larger or
smaller: set a `width` or `height` on it to size it otherwise. State inside it is kept while the room changes. Its
content is built inside its padding and border. Give a `grid` in it `.width(FULL)`, or its columns follow the widest
child.

```rust
fn tiles(names: Vec<String>) -> impl View {
    container(move |size| {
        let columns = if size.width < 480. { 1 } else { 3 };
        grid(each(names.clone(), |name| name.clone(), |name| text(name)))
            .columns(columns)
            .width(FULL)
            .gap(8)
    })
}
```

### Boxes

| Method | Does |
|---|---|
| `.background(color or gradient)` | Fills the box |
| `.border(width, color)`, `.border_top`, `.border_right`, `.border_bottom`, `.border_left` | A line inside the box. `.border_dashed()` makes it dashed |
| `.radius(n)`, `.radius_top`, `.radius_bottom`, `.radius_left`, `.radius_right`, `.radius_top_left`, `.radius_top_right`, `.radius_bottom_left`, `.radius_bottom_right`, `.radius_full()` | Round the corners |
| `.shadow(shadow)` | `Shadow::Small`, `Medium`, `Large`, `Shadow::new(x, y, blur, color)` with `.spread(n)` and `.inset()`, or an array of shadows |
| `.opacity(0.5)` | How solid the box and its content are |
| `.cursor(Cursor::Pointer)` | The mouse cursor: `Default`, `Pointer`, `Text`, `Grab`, `Grabbing`, `NotAllowed`, `Crosshair`, `ResizeX`, `ResizeY` |

An image also has `.object_fit(Fit::Cover)`. `Fit` is `Cover`, `Contain` (the default), `Fill`, `ScaleDown` or `None`. A side of a box can have its own colour on `column`, `row`, `grid` and
`text`. On other widgets the first colour set is used for all sides, and a plain `.border()` resets the sides.

```rust
fn note() -> impl View {
    column(text("Heads up"))
        .padding(12)
        .border_left(4, 0xf59e0b)
        .border_bottom(1, 0xe4e4e7)
        .radius_right(8)
        .shadow([Shadow::new(0, 1, 2, rgba(0x00000020)), Shadow::new(0, 8, 24, rgba(0x00000030))])
}
```

### Text

| Method | Does |
|---|---|
| `.color(c)`, `.size(n)`, `.font("Menlo")` | Colour, size and family |
| `.bold()`, `.weight(100..=900)`, `.italic()`, `.underline()`, `.strikethrough()` | Weight and decoration |
| `.text_align(Align)` | `Start`, `Center` or `End` |
| `.line_height(1.5)` | Times the text size |
| `.nowrap()`, `.truncate()` | One line, and one line that ends in an ellipsis |
| `.max_lines(n)` | On text and headings: break at `n` lines and end in an ellipsis |

A text style on a layout applies to the text inside it. A style on the text itself wins. A cut-off text keeps all of
it in the accessibility tree.

```rust
fn release_note(summary: String) -> impl View {
    column((
        heading2("Release notes").weight(600),
        text("Beta").italic().underline(),
        text(summary).max_lines(2),
        text("cargo run").font("Menlo").text_align(Align::Center),
        text("A very long file name that does not fit.rs").truncate(),
    ))
    .gap(4)
    .color(0x333333)
}
```

### States

`.hover(..)` and `.active(..)` take a closure that gets an empty `Look` and sets what changes. Only what the look
sets changes, and the widget keeps its other values. `.active` is while the mouse button is down.
`.group()` makes a widget a group, and `.group_hover(..)` and `.group_active(..)` on what is inside it follow the
pointer over the group. The nearest group counts. Where several apply at once, the later wins: `group_hover`,
`hover`, `group_active`, `active`.

`button`, `icon_button`, `link` and `pressable` have `.hover`, `.active` and `.focus_visible`, which replaces the
built-in focus ring. It shows from a key until a press. A disabled control takes none of them, but what is inside a
disabled group still follows it.

```rust
fn tile(title: &'static str) -> impl View {
    column((
        text(title).bold(),
        text("Open").group_hover(|it| it.color(0x2563eb).underline()),
    ))
    .padding(16)
    .border(1, 0xe4e4e7)
    .radius(8)
    .cursor(Cursor::Pointer)
    .hover(|it| it.border_color(0x2563eb).shadow(Shadow::Medium))
    .active(|it| it.opacity(0.8))
    .group()
}
```

### Motion

`.transition(150)` moves each value that changes to its new place in 150 milliseconds, instead of switching at once.
That is also so when the change comes from `hover`, `active`, `focus_visible` or a group. A change on the way
starts from what shows then. A widget that appears is there at once. `.transition(..)` returns the widget, so the
ease and the delay go inside the value: `.transition(motion(150).ease(Ease::Out).delay(50))`. It does nothing
inside a `hover` look.

`Ease` is `In`, `Out`, `InOut` (the default), `Linear` and `Bezier(a, b, c, d)`, the curve of `cubic-bezier`.
`a` and `c` are kept between 0 and 1. A `b` or `d` outside of that goes past the end and comes back.

`.animate(keyframes(ms))` goes through looks by itself. `.at(percent, |it| ..)` sets the look at that part of the
time, from 0 to 100. Where no keyframe sets a value at 0 or at 100, it is the value of the widget itself. `.ease()`
and `.delay()` work as in `motion`. `.times(n)` goes through them `n` times (at least once), `.repeat()` has no end,
and `.alternate()` goes backwards every second time. They start when the widget appears, and again when their time
or percentages change. They go over all other looks. At the end the widget keeps what the 100 keyframe sets, and
the rest goes back to the look of the widget. `Keyframes::pulse()` and `Keyframes::fade_in()` are ready ones.

These move: colours, a gradient to another gradient, opacity, lengths in pixels (sizes, `basis`, padding, gap,
offsets, border widths, radii, text size) and shadows when there are as many before as after. All the rest
switches at once, such as `AUTO`, `percent(..)` and `rem(..)`.

`app(..).reduce_motion(true)` stops all of it. Transitions switch at once, keyframes with an end jump to their end,
and endless ones stand still with the look of the widget. A running animation draws the window again on each frame.
An app with nothing that moves asks for none. In a test, `advance(duration)` draws once where the motion is then.

```rust
fn tile(title: &'static str) -> impl View {
    column((
        row(()).width(120).height(12).radius(4).background(0xe4e4e7).animate(Keyframes::pulse()),
        text(title).bold(),
    ))
    .padding(16)
    .border(1, 0xe4e4e7)
    .hover(|it| it.border_color(0x2563eb))
    .transition(motion(150).ease(Ease::Out))
    .animate(keyframes(300).at(0, |it| it.opacity(0.)))
}
```

### CSS to RustyUI

The docs site has the full table, with the Tailwind names. The short form:

| CSS | RustyUI |
|---|---|
| `display: flex`, `flex-direction` | `column(..)`, `row(..)` |
| `display: grid; grid-template-columns: repeat(3, 1fr)` | `grid(..).columns(3)` |
| `position: absolute; top: 8px` | `.absolute().top(8)` |
| `z-index` | `.z_index(n)`, among the children of one parent |
| `margin` | None. Use `.gap()` on the parent |
| `:hover`, `:active`, `group-hover:` | `.hover(..)`, `.active(..)`, `.group()` and `.group_hover(..)` |
| `transition: all 150ms ease-out` | `.transition(motion(150).ease(Ease::Out))` |
| `@keyframes`, `animation` | `.animate(keyframes(300).at(0, \|it\| ..))`, `Keyframes::pulse()` |
| `prefers-reduced-motion` | `app(..).reduce_motion(true)` |
| `text-overflow: ellipsis` | `.truncate()` |
| `clsx({ done: isDone })` | `.style_if(is_done, \|it\| it.strikethrough())` |

### Limits

- A later call wins. `.padding(16).padding_left(4)` leaves 4 on the left. `.padding_left(4).padding(16)` leaves 16,
  because `padding` sets the left side again.
- Grid columns are equal. There are no tracks of a fixed width.
- `z_index` compares the children of one parent. A high index inside a low box does not come out of it, as if every box had `isolation: isolate` in CSS. On the root of a row of a `list` it does nothing: each row stands alone in its box.
- A side colour is kept only on `column`, `row`, `grid` and `text`.
- The content of a `container` cannot size it.
- Left out, because GPUI 0.3.0 has no such thing: sticky, transform, filter, letter spacing and radial gradients.
  A rounded parent does not round the corners of its children, so give the child its own `radius`.
- `align`, `justify`, `wrap`, `center` and `gap` do nothing on `stack`. `scroll` and `list` do not have `align`,
  `justify` or `wrap`.
- `max_height` does not clip. Use `overflow_hidden()` to clip, or `scroll` to scroll.
- In a row without enough room, a text can break inside a word. Give the row more room, or use `wrap`.
- Inside `tooltip`, `grow` reaches the row only from a control written directly in it.
- A box with a `shadow` and no `background` lets the shadow show through it.
- There is no justified text. `text_align(Align::Stretch)` is the same as `Align::Start`.
- A `font` that is not installed is replaced by another font.

## Theme

Built-in widgets take their look from the `THEME` atom, so changing the theme is one `set`, such as
`THEME.set(Theme::dark())`. Change some fields and keep the rest with `..`:

```rust
fn apply_brand() {
    THEME.set(Theme {
        primary: Color::new(0x0f766e),
        font: "Inter",
        text_size: 15.,
        radius: 10.,
        ..Theme::light()
    });
}

fn saved() -> impl View {
    text("Saved").color(THEME.get().success)
}
```

Call `apply_brand` from an event, or in `main` before the app runs.

| Field | Type | Used for |
|---|---|---|
| `background` | `Color` | Behind the page, fields, selects, dialogs, tooltips and messages |
| `surface` | `Color` | Behind secondary buttons and disabled buttons and fields, and under the pointer on checkboxes, switches, radio buttons and selects |
| `surface_hover` | `Color` | Behind a secondary button, an icon button or a tab under the pointer. Where `text` on it has a contrast under 4.5 to 1, a tint of `text` takes its place. A dark theme built from `Theme::light()` must also set a dark `surface`, or a secondary button shows light text on light |
| `text` | `Color` | The usual text |
| `muted_text` | `Color` | Less important text, such as a placeholder |
| `border` | `Color` | Lines around and between things |
| `primary` | `Color` | The main action, links and what is switched on |
| `on_primary` | `Color` | Text on `primary` |
| `danger` | `Color` | Actions that destroy something, and errors |
| `on_danger` | `Color` | Text on `danger` |
| `success` | `Color` | What went well. For your widgets; no built-in widget uses it yet |
| `on_success` | `Color` | Text on `success` |
| `warning` | `Color` | What needs care. For your widgets; no built-in widget uses it yet |
| `on_warning` | `Color` | Text on `warning` |
| `focus` | `Color` | The ring around the control that has the keyboard |
| `radius` | `f32` | How round corners are, in pixels |
| `font` | `&'static str` | The font of the app. An empty name means the system font. On Linux it means a common font that is installed |
| `text_size` | `f32` | The size of the usual text, in pixels. Above 14, controls get taller too. Headings keep their own sizes |

## Control sizes

| Control | Size methods |
|---|---|
| `button`, `icon_button` | `.small()`, `.large()`, `.width(120)`, `.grow()`. Heights: small 24, default 32, large 40 pixels |
| `text_field`, `select` | `.width(240)`, `.grow()` |
| `text_area` | `.width(240)`, `.grow()`, `.rows(5)` for the height |
| `checkbox`, `switch`, `radio_group`, `link` | None |

On a control, `.grow()` takes the free room of a row, or the width of a column. The height stays. With `.width(n)`
too, `n` is where the control starts in a row, from which it grows, and in a column the width stays `n`. A growing
control shrinks in a tight row, and a button's label then wraps. A button's height is the least it can be: one with
a wrapped label grows to show every line.

Those heights are for a `text_size` of 14 or less. A larger `text_size` in the theme makes controls taller in step.

`.hide_label()` on a field, `select`, `checkbox`, `switch` or `radio_group` hides the label and keeps it as the name of
the control.

```rust
static QUERY: Atom<String> = atom(String::new);

fn search_bar() -> impl View {
    row((
        text_field("Search", &QUERY).hide_label().grow(),
        button("Go").primary().small(),
        button("Clear").large().width(120),
    ))
    .gap(8)
}
```

Controls have no `Style` methods. For padding or a background around one, put it in a `column` and style that.

## Pressable: a box you can press

`pressable` makes any content one button, such as a clickable card or row.

| Call | What it does |
|---|---|
| `pressable(name, child)` | `name` is a text. `child` is any widget |
| `.on_press(f)` | Runs `f` on a click, Enter or Space |
| `.disabled(bool)` | Disabled, it ignores mouse and keyboard, is skipped by Tab and fades |
| `.hover(\|it\| ...)` | The look under the pointer |
| `.active(\|it\| ...)` | The look while the mouse button is held down on it. It goes over the hover look |

```rust
#[widget]
fn invoice_card(number: u32, due: String, #[prop] on_open: Callback) -> impl View {
    let theme = THEME.get();
    let card = column((
        text(f!("Invoice {number}")).bold(),
        text(due.clone()).color(theme.muted_text),
    ))
    .gap(4);

    pressable(f!("Open invoice {number}, {due}"), card)
        .on_press(on_open)
        .padding(16)
        .width(320)
        .border(1, theme.border)
        .hover(|it| it.background(theme.surface).shadow(Shadow::Medium))
        .active(|it| it.opacity(0.8))
}
```

- Tab reaches it. Enter or Space presses it.
- It has the role button and the name you gave. The content is marked as hidden, so put what matters in the name.
- Do not put a control inside, such as a button or a field.
- `hover` and `active` change only what you set in them. Use colours, `shadow` and `opacity` there, so nothing moves.
- There is no hover look until you give one. By itself it has the pointer cursor, rounded corners, the focus ring
  and fading while disabled.
- While the keyboard is in use, the hover look does not show.
- It is a box like a `column`, with the [styling](#styling) methods. It has no `align`, `justify` or `wrap`. Lay out
  the content in a `column` or `row` inside it.

## Widgets

A widget that a user can operate takes a name, and leaving it out does not compile. `list` and `scroll` are the
exception: name them with `.label()`.

| Group | Widgets |
|---|---|
| Layout | `column`, `row`, `stack`, `scroll`, `spacer`, `divider` |
| Content | `text`, `heading1` to `heading6`, `image(src, "description")`, `decorative_image(src)`, `icon`, `spinner` |
| Actions | `button("Save")`, `icon_button("trash", "Delete")`, `link("Docs", "https://...")`, `pressable("Open", content)` |
| Input | `text_field`, `text_area`, `checkbox`, `switch`, `radio_group`, `select` |
| Overlay | `dialog(open, "Title", children)`, `tooltip("Hint", child)`, `toast("Saved")`, `toast_error("Failed")` |
| Data | `list(items, key, view)`, which draws only visible rows; `tabs` |
| Escape hatch | `raw(gpui_element)` |

`heading1` to `heading6` are bold, at 32, 28, 24, 20, 18 and 16 pixels. The level goes into the accessibility tree, so
choose the number by the page outline and change the look with `.size()`: `heading2("Billing").size(20)`.

A `link` opens only `http`, `https` and `mailto` addresses, whatever the case or the spaces around them. Any
other address is logged and does nothing, because it is often data from someone else and could start a file or a
program. A `mailto` address with an `attach` or `attachment` key in its query is refused too, because some mail
clients attach the file it names. `.on_press(f)` replaces the opening, so the app decides what to do with any other address.

`each` draws every item. `list` is for long data. `scroll` and `list` take `.label("Log")`, which names the area in
the accessibility tree.

## A whole app

```rust
use rustyui::prelude::*;

#[derive(Clone, PartialEq)]
struct Todo { id: u32, title: String, done: bool }

static TODOS: Atom<Vec<Todo>> = atom(|| vec![]);
static LEFT: Derived<usize> = derived(|| TODOS.with(|list| list.iter().filter(|t| !t.done).count()));

#[widget]
fn todo_app() -> impl View {
    column((
        heading1("Todos"),
        add_todo(),
        each(TODOS.get(), |t| t.id, |t| {
            let id = t.id;
            todo_row(t)
                .on_toggle(move || TODOS.update(|list| {
                    if let Some(t) = list.iter_mut().find(|t| t.id == id) { t.done = !t.done }
                }))
                .on_remove(move || TODOS.update(|list| list.retain(|t| t.id != id)))
        }),
        text(f!("{LEFT} left")),
    ))
    .gap(12)
    .padding(16)
}

#[widget]
fn add_todo() -> impl View {
    let title = use_state(String::new());
    let next_id = use_state(1);

    let add = move || {
        if title.get().is_empty() { return }
        let todo = Todo { id: next_id.get(), title: title.get(), done: false };
        TODOS.update(|list| list.push(todo));
        next_id.update(|n| *n += 1);
        title.set(String::new());
    };

    row((
        text_field("New todo", title).on_submit(add),
        button("Add").on_press(add),
    ))
    .gap(8)
}

#[widget]
fn todo_row(todo: Todo, #[prop] on_toggle: Callback, #[prop] on_remove: Callback) -> impl View {
    let mark = if todo.done { "[x]" } else { "[ ]" };
    row((
        button(f!("{mark} {todo.title}")).on_press(on_toggle),
        icon_button("x", f!("Delete {todo.title}")).on_press(on_remove),
    ))
    .gap(8)
}

fn main() {
    app("Todos").run(todo_app);
}
```

## What catches mistakes

| Mistake | Result |
|---|---|
| Missing required prop, or no name on an icon button | Does not compile |
| Writing to a `derived` value | Does not compile |
| Using a variable in `use_memo`, `use_effect` or `use_resource` without passing it | Does not compile |
| Using `State` in another thread | Does not compile |
| Declaring an atom or `derived` value as `const` instead of `static`, then calling `get` or `set` on it | Does not compile. Printing it with `f!` stops, and says to use `static` |
| Using an atom in another thread | Stops, and says to set it from `spawn` |
| An empty or unclosed `{` in `f!` | Does not compile, and says how to fix it |
| Using a plain list as a child | Does not compile, and suggests `each` |
| Changing state while drawing | Stops, and says to use an event or `use_effect` |
| Calling `use_state` in a loop | Stops, and says to make a widget |
| Forgetting `#[widget]` on a function with state, and using it twice | Stops, and says to add `#[widget]` |

## How it works underneath

- Values live in RustyUI's own store on the main thread. GPUI is told when to redraw.
  This is why reads and writes need no context argument, and it limits a process to one app per thread.
- A widget written with `#[widget]` is one GPUI entity. A `column`, `row` or `grid` is one element, drawn by `frame.rs`.
- `column`, `row` and `each` give every child an identity, a number made from its place and key, so state follows
  a list item by its key.
- All writes in one event are applied together before the next frame.

When GPUI starts to cache entities or skip parents, RustyUI must mark a widget as changed whenever its
props change. That stays inside the framework, and app code does not change.

## Choices made

| Choice | Instead of | Why |
|---|---|---|
| Plain functions for every widget | A JSX-like macro, or `column![...]` | One way to call everything, and editor tools keep working. The cost is double parentheses around several children |
| No context argument | `count.get(cx)` | Less to write and learn. The cost is that a write during drawing fails when run, not when compiled |
| `f!("...")` for text with values | `format!`, or rewriting every string inside a widget | `format!` accepts only plain names between braces. Rewriting strings would hide the `f!`, but the same text would print its braces outside a widget |
| State and atoms only | Also a provider | One idea less. It can be added later without breaking apps |
| Dependencies as arguments | A dependency list | A captured variable does not compile. An atom that is read inside is not checked |

## Status

| Part | State |
|---|---|
| Everything on this page not listed below | In the alpha, with tests |
| Slider, date picker, table, menu, combobox | After the alpha |
| Navigation, keyboard shortcuts | Not designed |
| Images from the web | After the alpha. `image` takes a file path |
| macOS and Windows | Built and tested by CI. No one has used a window there yet |
| Web and mobile | Not tested |
| Real screen readers | Not tested. Tests check the accessibility tree that GPUI produces |
