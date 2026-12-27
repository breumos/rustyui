# RustyUI API

Status: final design, built in `0.1.0-alpha.3`. [Styling](#styling), [control sizes](#control-sizes),
[`pressable`](#pressable-a-box-you-can-press) and the full [theme](#theme) are new in it. Exact widget signatures:
`docs/architecture/interface-contract.md`.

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

A style is a method call. It works on `column`, `row`, `stack`, `scroll`, `list`, `text`, headings, images and
[`pressable`](#pressable-a-box-you-can-press).
Numbers are pixels and colours are `0xRRGGBB`. A colour method also takes a `Color`, such as one from the theme.
An `icon` is the exception: it has only `.size()` and `.color()`.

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

### CSS to RustyUI

| CSS | RustyUI |
|---|---|
| `display: flex; flex-direction: column` or `row` | `column(...)`, `row(...)` |
| `gap: 8px` | `.gap(8)` |
| `padding: 16px` | `.padding(16)` |
| `padding: 8px 16px` | `.padding_y(8).padding_x(16)` |
| `padding-top`, `-bottom`, `-left`, `-right` | `.padding_top(8)`, `.padding_bottom(8)`, `.padding_left(8)`, `.padding_right(8)` |
| `margin` | None. Use `.gap()` on the parent |
| `width`, `height` | `.width(240)`, `.height(120)`. The parent does not shrink them |
| `min-width`, `max-width` | `.min_width(200)`, `.max_width(600)` |
| `min-height`, `max-height` | `.min_height(100)`, `.max_height(400)` |
| `flex: 1` | `.grow()` |
| `border: 1px solid #e4e4e7` | `.border(1, 0xe4e4e7)` |
| `border-top`, `-bottom`, `-left`, `-right` | `.border_top(1, color)`, `.border_bottom(1, color)`, `.border_left(1, color)`, `.border_right(1, color)` |
| `border-radius: 8px` | `.radius(8)` |
| `box-shadow` | `.shadow(Shadow::Small)`, `Shadow::Medium` or `Shadow::Large` |
| `opacity: 0.5` | `.opacity(0.5)` |
| `background` | `.background(0xffffff)` |
| `color` | `.color(0x333333)` |
| `align-items` | `.align(Align::Start)`, `Center`, `End`, `Stretch`. `.center()` is short for `Center` |
| `justify-content` | `.justify(Justify::Start)`, `Center`, `End`, `Between` |
| `flex-wrap: wrap` | `.wrap()` |
| `font-size: 20px` | `.size(20)` |
| `font-weight: 600` | `.weight(600)`. `.bold()` is 700 |
| `font-style: italic` | `.italic()` |
| `text-decoration: underline`, `line-through` | `.underline()`, `.strikethrough()` |
| `line-clamp: 2` | `.max_lines(2)`, on text and headings |
| `text-align: center` | `.text_align(Align::Center)` |
| `font-family: Menlo` | `.font("Menlo")` |
| `clsx({ done: isDone })` | `.style_if(is_done, \|it\| it.strikethrough())` |

### Align and justify

`align`, `justify` and `wrap` are on `column` and `row`. `justify` places children along the layout: top to
bottom in a column, left to right in a row. `align` places them across it.

| Value | `align`, across | `justify`, along |
|---|---|---|
| `Start` | Left of a column, top of a row | Together at the start. This is the default |
| `Center` | In the middle | Together in the middle |
| `End` | Right of a column, bottom of a row | Together at the end |
| `Stretch` | From side to side. This is the default | Not a `Justify` value |
| `Between` | Not an `Align` value | First and last at the ends, free space shared between |

`justify` shows only where the layout is larger than its children.

```rust
fn toolbar() -> impl View {
    row((text("Files"), button("New"), button("Delete").danger()))
        .gap(8)
        .align(Align::Center)
        .justify(Justify::End)
}

fn tags(names: Vec<String>) -> impl View {
    row(each(names, |name| name.clone(), |name| text(name).padding_x(8)))
        .gap(8)
        .wrap()
}
```

### Text styles

```rust
fn release_note(summary: String) -> impl View {
    column((
        heading2("Release notes").weight(600),
        text("Beta").italic().underline(),
        text(summary).max_lines(2),
        text("$120.00").strikethrough(),
        text("cargo run").font("Menlo").text_align(Align::Center),
    ))
    .gap(4)
    .color(0x333333)
}
```

A text style on a layout applies to the text inside it. A style on the text itself wins. A text that is longer
than `max_lines` ends in an ellipsis, and the accessibility tree keeps all of it.

### A style on a condition

`style_if` applies a style only when the condition holds.

```rust
fn task_title(title: String, done: bool) -> impl View {
    text(title).style_if(done, |it| it.strikethrough().opacity(0.6))
}
```

### A reusable look

A look used in several places is a plain function. It replaces a CSS class or a styled component.

```rust
fn panel<S: Style>(it: S) -> S {
    let theme = THEME.get();
    it.padding(16)
        .radius(theme.radius)
        .border(1, theme.border)
        .shadow(Shadow::Small)
}

fn plan() -> impl View {
    panel(column((text("Team plan"), button("Change"))))
        .gap(8)
        .padding(24) // the later call wins
}
```

`max_lines`, `align`, `justify` and `wrap` are not `Style` methods, so set them outside such a function.

### Limits

- A later call wins. `.padding(16).padding_left(4)` leaves 4 on the left. `.padding_left(4).padding(16)` leaves 16,
  because `padding` sets the left side again.
- A box has one border colour. The last border call sets it for every side.
- There is no margin. Use `gap`.
- `align`, `justify`, `wrap`, `center` and `gap` do nothing on `stack`. `scroll` and `list` do not have
  `align`, `justify` or `wrap`.
- `max_height` does not clip. What does not fit still shows. Use `scroll` to scroll it.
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
| `.pressed(\|it\| ...)` | The look while the mouse button is held down on it. It goes over the hover look |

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
        .pressed(|it| it.opacity(0.8))
}
```

- Tab reaches it. Enter or Space presses it.
- It has the role button and the name you gave. The content is marked as hidden, so put what matters in the name.
- Do not put a control inside, such as a button or a field.
- `hover` and `pressed` change only `background`, `color`, `border_color`, `shadow` and `opacity`, so nothing moves.
  Any other method there does not compile.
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

- Values live in RustyUI's own store on the main thread. GPUI is told when to redraw. Today it then draws the whole window again.
  This is why reads and writes need no context argument, and it limits a process to one app per thread.
- Each widget is one GPUI entity, the boundary GPUI plans to cache automatically.
- `column`, `row` and `each` give every child an identity, so state follows a list item by its key.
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
| Slider, date picker, table, menu, grid, combobox | After the alpha |
| Navigation, animation, keyboard shortcuts | Not designed |
| Images from the web | After the alpha. `image` takes a file path |
| macOS and Windows | Built and tested by CI. No one has used a window there yet |
| Web and mobile | Not tested |
| Real screen readers | Not tested. Tests check the accessibility tree that GPUI produces |
