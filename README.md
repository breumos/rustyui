# RustyUI

Desktop apps in Rust, with a widget API that feels familiar after React. It is built on
[GPUI](https://crates.io/crates/gpui), but your app code does not touch GPUI unless you use `raw`.

![A week planner built with RustyUI. Projects are on the left. In the middle, five days show how full they are above the tasks of Tuesday, grouped into in progress, to do and done. On the right is the open task, with its day, time, steps and notes.](docs/images/planner-light.png)

This is the [`planner`](crates/rustyui/examples/planner.rs) example, in one file of app code. Run it
with `cargo run --example planner`.

## Status

- Alpha (`0.1.0-alpha.4`). Names and behavior can change.
- Not on crates.io.
- Tested on Linux only. CI compiles and tests it on macOS and Windows. Nobody has opened a window
  there yet.
- Not in the alpha: slider, date picker, table, menu, combobox, navigation, web, and mobile.
- Speed: over 12 actions in three apps, a change takes about 1.05 times the CPU time of plain GPUI, from 0.77 to 1.71
  times, on Linux. [Benchmarks](benchmarks/README.md) also compares it with React and with a web build.

## What is in it

- Layouts, text, images, buttons, inputs, dialogs, tabs and long lists, ready to use.
- [`pressable`](docs/api.md#pressable-a-box-you-can-press): any content as one button, such as a clickable card.
- [Styling](docs/api.md#styling) with method calls and names that sound like Tailwind, such as `.padding(16).radius(8).shadow(Shadow::Small)`: grid, absolute position, gradients, hover and group states, container queries, [transitions and keyframes](docs/api.md#motion). See `cargo run -p rustyui --example styling`.
- A light and a dark [theme](docs/api.md#theme) that you can change.

## Set up Ubuntu

Install Git, curl and the packages that the build needs:

```sh
sudo apt-get update
sudo apt-get install git curl build-essential pkg-config libfontconfig-dev \
	libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
```

Install Rust with [rustup](https://rustup.rs), then load it into this terminal. RustyUI is built with Rust 1.100.0.

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
```

A window also needs a graphics driver. Most desktops have one. If no window opens, install the
Vulkan driver:

```sh
sudo apt-get install libvulkan1 mesa-vulkan-drivers
```

## Set up macOS or Windows

CI builds and tests RustyUI on both, but nobody has followed these steps by hand yet.

- **macOS:** install Xcode from the App Store, and open it once so that it finishes its setup. It brings Git with it.
  Then install Rust with the `curl` command above.
- **Windows:** install [Git](https://git-scm.com/downloads/win), the
  [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with "Desktop development with C++", and
  Rust with the installer from [rustup.rs](https://rustup.rs).

## Run the examples

```sh
git clone https://github.com/breumos/rustyui
cd rustyui
cargo run --example planner
cargo run --example counter
cargo run --example todo
cargo run --example gallery
```

| Example | What it shows |
|---|---|
| [`planner`](crates/rustyui/examples/planner.rs) | A whole app: shared state, filters, dialogs, and its own light and dark theme |
| [`counter`](crates/rustyui/examples/counter.rs) | The smallest app |
| [`todo`](crates/rustyui/examples/todo.rs) | State shared by several widgets |
| [`gallery`](crates/rustyui/examples/gallery.rs) | Every built-in widget, with a light and dark switch |

![The same planner in its dark theme](docs/images/planner-dark.png)

## Add it to your project

Cargo cannot take this repository as a git dependency yet. The repository uses Git's SHA-256 object
format, and Cargo stops with `unknown object format 'sha256'`.

Clone the repository next to your project, and depend on the path:

```toml
[dependencies]
rustyui = { path = "../rustyui/crates/rustyui" }
```

## A counter

Put this in `src/main.rs`, and start it with `cargo run`:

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

fn main() {
    app("Counter").run(|| counter(0));
}
```

If you know React, read it like this:

| Line | In React |
|---|---|
| `use rustyui::prelude::*;` | One import for everything an app uses |
| `#[widget]` | A component with its own state. A function with no state and no optional props does not need it |
| `fn counter(start: i32) -> impl View` | `function Counter({ start }: { start: number })`. `i32` is a whole number |
| `let count = use_state(start);` | `const [count, setCount] = useState(start)`. One handle reads and writes |
| `column((...))` | `<div className="flex flex-col">`. The second pair of parentheses holds the children |
| `text(f!("Count: {count}"))` | `` `Count: ${count}` `` |
| `move \|\| ...` | An arrow function, `() => ...` |
| `count.update(\|n\| *n += 1)` | `setCount(n => n + 1)`. `*n` is the number inside `n` |
| `count.set(start)` | `setCount(start)` |
| `.gap(8)` | `gap: 8px` |
| `app("Counter").run(\|\| counter(0));` | `render(<Counter start={0} />)`. `"Counter"` is the window title |

## State

| The value is used by | Use | Closest in React and Jotai |
|---|---|---|
| One widget | `use_state` | `useState` |
| A widget and its children | `use_state`, passed as a prop | Lifting state up |
| Distant parts of the app: theme, user, cart | `atom` | `atom` |
| Something calculated from atoms | `derived` | A derived atom |
| Something loaded | `use_resource` | `useQuery` |

There is no provider and no context. Reading a value subscribes the widget, so it draws again when
the value changes.

## Learn more

- [The docs site](https://rustyui.vercel.app): guides and a page for each widget. Its source is in [`website/`](website/README.md).
- [The API guide](docs/api.md): widgets, state, hooks, and styling.
- [Exact widget signatures](docs/architecture/interface-contract.md)
- [What changed in each version](CHANGELOG.md)

## License

[MIT](LICENSE)
