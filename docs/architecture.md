# Architecture

Status: proposal. No code exists yet.

**Goal.** A Flutter-like widget API in Rust, on GPUI, for desktop and web, accessible on both. Then a
native client for Laravel Rust. Mobile follows once GPUI supports it.

[landscape.md](landscape.md) covers competitors, the size of GPUI and Flutter parity.

## Decisions

| # | Decision | Why |
|---|---|---|
| 1 | Flutter's API, GPUI's runtime | A second widget runtime would discard GPUI's layout, lists, focus and accessibility |
| 2 | Build on `gpui-base` for behavior | Text editing, popups and virtual lists take years to get right |
| 3 | Web accessibility comes first | It is the biggest gap in the field and the biggest risk in our goal |
| 4 | Talk to Laravel through Inertia | Existing handlers work unchanged |

## The widget layer: two shapes

### Shape A: our own runtime

Port Flutter's three trees (widget, element, render object) and use GPUI only to paint.

```rust
trait Widget       { fn create_element(self: Rc<Self>) -> Box<dyn ElementNode>; }
trait RenderObject { fn layout(&mut self, c: BoxConstraints) -> Size; fn paint(&self, p: &mut Painter); }
```

This gives exact Flutter semantics, including slivers. It also gives every piece of state two possible
owners, ours and GPUI's, and no GPUI component could be dropped in. Waft took this route without GPUI,
and its widgets and Material crates are about 730,000 lines.

### Shape B: a thin layer over GPUI (chosen)

A widget is a plain struct that turns into a GPUI element. We add only what GPUI lacks.

```rust
pub trait Widget: Sized + 'static {
    fn build(self, cx: &mut BuildCx<'_>) -> impl IntoElement;
}

pub trait StatefulWidget: Sized + 'static {
    type State: 'static;
    fn create_state(&self) -> Self::State;
    fn build(self, state: &mut Self::State, cx: &mut StateCx<'_, '_, Self::State>) -> impl IntoElement;
}

impl<S> StateCx<'_, '_, S> {
    /// The only way to change state: an event handler that rebuilds this widget.
    pub fn on<E>(&self, f: impl Fn(&mut S, &E, &mut Context<S>) + 'static) -> impl Fn(&E, &mut Window, &mut App);
}

/// Every container takes children this way.
pub struct Child { key: Option<ElementId>, element: AnyElement }
impl<T: IntoElement> From<T> for Child;   // position is the identity
impl From<Keyed> for Child;               // `.key(id)` is the identity

pub fn provide<T: 'static>(value: T, child: impl IntoElement) -> Provide<T>;
impl BuildCx<'_> { pub fn inherited<T: Clone + 'static>(&self) -> Option<T>; }
```

`#[derive(Widget)]` or `#[derive(StatefulWidget)]` writes the `IntoElement` impl. Rust's orphan rule
forbids a blanket one.

Because children are ordinary GPUI elements, any GPUI or GPUI Kit component works inside our widgets.
The price is flexbox layout instead of Flutter's constraints, and no slivers.

### Who owns each piece of state

| State | Owner |
|---|---|
| One widget's state | The GPUI entity behind `StatefulWidget` |
| State shared between widgets | A GPUI `Entity<T>` the caller creates |
| Theme, locale, text direction | `provide`; nearest wins |
| Focus, scroll, hover | GPUI |
| Current page, its props and errors | The server, mirrored by the Laravel client |

### State identity

GPUI finds a widget's state by its ID path. In raw GPUI, two unkeyed stateful siblings made in a loop get
the same ID and silently share one state. In our test, clicking one counter changed both.

Every container therefore wraps each child in a slot whose ID is the child's key or position. This
matches Flutter: unkeyed state follows position, and keyed state follows the item.

### Accessibility in the types

An interactive widget without a name should not compile.

```rust
Button::new("Save")                          // the visible text is the name
IconButton::new(Icon::Trash, "Delete post")  // the name is a required argument
Image::new(src, "Team photo")
Image::decorative(src)                       // opting out is explicit
Pressable::new(Role::Button, "Open menu", child)
```

There is no bare `on_tap` for arbitrary widgets.

## The web accessibility bridge

GPUI already builds a semantics tree every frame and passes it to the platform window through three hooks:
`a11y_init`, `a11y_tree_update` and `a11y_update_window_bounds`. The web backend leaves them empty.

The bridge mirrors that tree into transparent DOM elements with ARIA roles over the canvas, and sends
clicks and focus back as `ActionRequest`s. Flutter Web uses the same approach.

Two ways to install it:

1. **Upstream (preferred).** Propose it to GPUI. Its contributing guide welcomes accessibility and
   platform-support pull requests, but asks for a discussion before a feature.
2. **Until then,** our own `Platform` that wraps `WebPlatform`. `Application::with_platform` is public. The
   wrapper has to forward about 190 methods, so it is a stopgap.

Browsers don't announce that a screen reader is running, so the bridge needs an activation rule. Flutter uses
a hidden "Enable accessibility" button. Starting always-on is simpler and safer; measure the cost first.

## Laravel Rust integration: two shapes

### Shape C: typed RPC

A `#[server]` macro generates a client function and an API route. Types are checked end to end, but
every app needs a second set of handlers. Validation errors, redirects, flash messages and login all have
to be redesigned.

### Shape D: an Inertia client (chosen)

An Inertia handler returns a page name and its props. React is one client for that. We write another.

```rust
// The app's existing Laravel handler, unchanged:
pub async fn create() -> Page { inertia::render("Posts/Create", CreateProps { max: 5 }) }

// The GPUI client:
pub trait Page: 'static {
    const COMPONENT: &'static str;                       // "Posts/Create"
    type Props: DeserializeOwned + 'static;
    fn build(props: &Self::Props, cx: &mut PageCx<'_>) -> impl IntoElement;
}

LaravelApp::new("https://example.com").page::<PostsCreate>().page::<PostsIndex>().run();

pub struct Form<T: Serialize> { pub data: T, /* errors and processing are read-only */ }
impl<T: Serialize> Form<T> {
    pub fn error(&self, field: &str) -> Option<&str>;    // fed by Laravel's validator
    pub fn submit(&mut self, visit: Visit, cx: &mut Context<Self>);
}
```

`LaravelApp` hides cookies, CSRF, redirects, partial reloads and version checks. Page authors never see them.

### Sharing types

Laravel Rust does not compile to WebAssembly, so the client can't depend on it. The app gets a small
`contract` crate whose Laravel attributes apply only on the server:

```rust
#[cfg_attr(feature = "server", laravel::input, validate(anyone))]
#[cfg_attr(not(feature = "server"), derive(Serialize))]
pub struct NewPost {
    #[cfg_attr(feature = "server", validate(required, max_length(255)))]
    pub title: String,
}
```

A `#[contract]` macro will write those attributes. Validation runs only on the server.

## Crates

```text
app ──► rustyui ───────────► gpui-base ──► gpui
  │        └─► rustyui-web (web only: accessibility bridge)
  ├────► rustyui-laravel ──► rustyui
  └────► contract ◄──────── Laravel server
```

| Crate | Hides from its callers |
|---|---|
| `rustyui` | GPUI's element phases, IDs and entities |
| `rustyui-macros` | The derives |
| `rustyui-web` | DOM and ARIA. Deleted if the bridge lands upstream |
| `rustyui-laravel` | The Inertia protocol, cookies and CSRF |

`rustyui` never depends on `rustyui-laravel`.

## What was tested

Throwaway spikes against `gpui` 0.3.0 and `laravel-rust` 0.5.0:

| Claim | Result |
|---|---|
| `StatefulWidget` state survives a parent rebuild | Pass |
| Position and key identity behave like Flutter | Pass |
| Nearest `provide` wins, doesn't leak, and survives a child-only rebuild | Pass |
| `Expanded` maps to flexbox | Pass, one simple case |
| Roles and names reach the semantics tree | Pass, headless |
| An unmodified Laravel handler serves a non-browser client: page, CSRF, validation errors, flash, partial reload | Pass, with `curl` |
| `contract` type compiles for both WebAssembly and the server | Pass |
| **The web accessibility bridge** | **Not tested** |
| Login, two-factor, live props and file uploads from a native client | Not tested |

## Order of work

| Milestone | Done when |
|---|---|
| 0. Web accessibility bridge | A screen reader reads and presses a GPUI button and edits a text field in a browser |
| 1. Widget core | Counter and to-do apps run on desktop and web from one source, with keyboard and screen reader |
| 2. Laravel client | Log in, list, create and see validation errors against an unmodified Laravel app, on desktop and web |
| 3. Breadth | Navigation, forms, dialogs, tables, theming |
| 4. Mobile | iOS gets an accessibility bridge; Android waits for a maintained backend |

If milestone 0 fails, GPUI cannot meet the accessibility goal on the web. Stop and choose another web
renderer before building widgets.

## Risks

| Risk | Response |
|---|---|
| `rustyui` is taken on crates.io by a similar toolkit | Pick a new name before the first publish |
| GPUI is pre-1.0 | Pin exact versions; upgrade GPUI and `gpui-base` together |
| `gpui-base` belongs to another company | Keep its types out of our public API so it can be replaced |
| Laravel Rust is in beta | Depend on the Inertia protocol, not on Laravel's internals |
| Installed desktop apps lag behind the server | Inertia's version check assumes a page reload. Native clients need their own contract version |
| Threaded web builds need nightly Rust and cross-origin isolation headers | Default to GPUI's single-threaded web mode |
