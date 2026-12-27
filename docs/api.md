# RustyUI API

Status: final design, built in `0.1.0-alpha.2`. Exact widget signatures: `docs/architecture/interface-contract.md`.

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

Add `#[widget]` when it has its own state or optional props. The attribute gives each copy its own state,
turns `#[prop]` parameters into methods, and lets the widget redraw without its parent.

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
or `set` on one does not compile. Printing one with `f!("{COUNT}")` still compiles, but the result is
unreliable.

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
needs goes through the first argument, so a forgotten variable is a compile error rather than stale data.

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

Methods on `column`, `row` and `text`. Numbers are pixels and colours are `0xRRGGBB`.

```rust
column(...).gap(8).padding(16).width(240).grow().center().background(0xffffff).radius(8)
text("Hi").size(20).bold().color(0x333333)
```

Built-in widgets take their look from the `THEME` atom, so changing the theme is one `set`:

```rust
THEME.set(Theme::dark());
text("Hi").color(THEME.get().primary)
```

Controls such as `button` have no size methods. Put one in a `column` with a `.width(...)` to size it.

## Widgets

A widget that a user can operate requires a name for screen readers.

| Group | Widgets |
|---|---|
| Layout | `column`, `row`, `stack`, `scroll`, `spacer`, `divider` |
| Content | `text`, `heading1` to `heading6`, `image(src, "description")`, `decorative_image(src)`, `icon`, `spinner` |
| Actions | `button("Save")`, `icon_button("trash", "Delete")`, `link("Docs", "https://...")` |
| Input | `text_field`, `text_area`, `checkbox`, `switch`, `radio_group`, `select` |
| Overlay | `dialog(open, "Title", children)`, `tooltip("Hint", child)`, `toast("Saved")`, `toast_error("Failed")` |
| Data | `list(items, key, view)`, which draws only visible rows; `tabs` |
| Escape hatch | `raw(gpui_element)` |

`heading1` to `heading6` are bold, at 32, 28, 24, 20, 18 and 16 pixels. Screen readers announce the level, so
choose the number by the page outline and change the look with `.size()`: `heading2("Billing").size(20)`.

A `link` opens only `http`, `https` and `mailto` addresses, whatever the case or the spaces around them. Any
other address is logged and does nothing, because it is often data from someone else and could start a file or a
program. A `mailto` address with an `attach` or `attachment` key in its query is refused too, because some mail
clients attach the file it names. `.on_press(f)` replaces the opening, so the app decides what to do with any other address.

`each` draws every item. `list` is for long data. `scroll` and `list` take `.label("Log")`, which names the area for
screen readers.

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
| Declaring an atom or `derived` value as `const` instead of `static`, then calling `get` or `set` on it | Does not compile. Printing it with `f!` still compiles and is unreliable, so always use `static` |
| Using an atom in another thread | Stops, and says to set it from `spawn` |
| An empty or unclosed `{` in `f!` | Does not compile, and says how to fix it |
| Using a plain list as a child | Does not compile, and suggests `each` |
| Changing state while drawing | Stops, and says to use an event or `use_effect` |
| Calling `use_state` in a loop | Stops, and says to make a widget |
| Forgetting `#[widget]` on a function with state, and using it twice | Stops, and says to add `#[widget]` |

## How it works underneath

- Values live in RustyUI's own store on the main thread. GPUI is only told which widget to redraw.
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
| Dependencies as arguments | A dependency list | Forgetting a variable is impossible |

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
