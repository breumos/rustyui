# Landscape and parity overview

Snapshot: 2026-12-26. Read from source checkouts and crates.io, except where a row says otherwise.
Downloads are crates.io 90-day figures. CI traffic inflates them, so treat them as orders of magnitude.

## GPUI today

GPUI moved out of the Zed repository into [zed-industries/gpui](https://github.com/zed-industries/gpui)
on 2026-12-09 with version 0.3.0. It is Apache-2.0 and pre-1.0, so releases can break its API.

| Backend | State | Accessibility bridge |
|---|---|---|
| macOS, Windows, Linux (X11 and Wayland) | Production; ships Zed | Yes, through AccessKit |
| Web (WebAssembly, WebGPU or WebGL2, one canvas) | Supported | **None.** `gpui_platform_web` never overrides the `a11y_*` hooks |
| iOS | Experimental | **None** |
| Android | No upstream backend; third-party [gpui-mobile](https://github.com/itsbalamurali/gpui-mobile) | Not checked |

### How big is it?

- About 250,000 lines of Rust across 20 crates, including tests. The core `gpui` crate has about 135,000.
- About 580 public structs, enums, traits and type aliases in the core crate.
- About 15 built-in element modules, such as `div`, `text`, `img`, `svg`, `canvas`, `list`, `uniform_list`,
  `anchored` and `container_query`.

It is a deep engine with a small widget vocabulary. It has no button, no text field and no navigator.
Those belong to the layer above, which is the layer this project is about.

## Who is already doing this

| Project | Built on GPUI | API style | Targets | Accessibility | Notes |
|---|---|---|---|---|---|
| [GPUI Kit](https://github.com/longbridge/gpui-kit) 1.1 | Yes | GPUI builders | Desktop; web as a showcase; mobile experimental | Desktop yes. Its docs say not to assume browser support | 75+ components, 1.2M downloads. The leader |
| [RustUI](https://github.com/abouzoubaa/rustui) | Yes, vendored fork | SwiftUI | Desktop, web | Open item in its README | Work in progress |
| RichUI | Yes, per search results | Flutter | Desktop | Not checked | Repository could not be fetched |
| [Waft](https://github.com/waos-dev/waft) 0.18 | No, own engine | **Flutter port** | Desktop, iOS, Android, web | **Deferred**, per its AGENTS.md | About 730,000 lines in its widgets and Material crates |
| [Fission](https://github.com/fission-ui/fission) 0.16 | No | Flutter-like | Desktop, mobile, web, SSR | AccessKit on native; web not checked | 630 downloads |
| [Frust](https://github.com/frust-rs/frust) 0.6 | No | Flutter-like | Mobile first | Not checked | 1,400 downloads |
| [rustyui](https://crates.io/crates/rustyui) 0.1 | No | Signals | Desktop | None yet, per its README | **Already owns our crate name** |

So seven projects cover parts of this idea, and four of them aim at a Flutter-like API.
"Flutter for Rust" alone is not a gap. Two things are:

1. **Browser accessibility for a canvas-drawn Rust UI.** We found no project here that ships it.
2. **A Laravel Rust client.** We found none.

## Laravel Rust today

[Laravel for Rust](https://github.com/laravel/rust-framework) is official, MIT-licensed and in public
beta (0.5.0). It is built on Axum and Tokio. Its default frontend is Inertia with React.
The repository does not accept outside pull requests, only issues, so the integration must live on our side.

[Suprnova](https://github.com/eas4ai/suprnova) is an unofficial Laravel-style framework with the same Inertia idea.

## Flutter parity on GPUI

**Have**: GPUI provides it. **Kit**: `gpui-base` provides it. **Build**: we write it. **Gap**: needs engine work.

| Flutter | Status | Where it comes from |
|---|---|---|
| `StatelessWidget` | Have | `RenderOnce` |
| `StatefulWidget`, `setState` | Build (thin) | `use_keyed_state` and `cx.notify()` |
| `Key` | Build (thin) | `ElementId`. Unkeyed siblings collide in raw GPUI; see [architecture](architecture.md#state-identity) |
| `InheritedWidget`, `Theme.of` | Build (thin) | GPUI has only app-wide globals |
| `Row`, `Column`, `Expanded`, `Wrap`, `Stack`, `Positioned` | Build (thin) | Flexbox and absolute positioning |
| `GridView`, CSS-style grid | Have | Taffy grid |
| `LayoutBuilder` | Have | `container_query` |
| Custom `RenderObject` | Have | The `Element` trait |
| `CustomPaint` | Have | `canvas` and paths |
| `ListView.builder` | Have | `list`, `uniform_list` |
| Slivers, collapsing headers | Gap | No composable scroll protocol |
| `TextField`, `Form` | Kit, plus Build for `Form` | GPUI has input-method plumbing but no field |
| Buttons, checkbox, slider, select, date picker | Kit | Behavior from `gpui-base`; we supply the look |
| `Dialog`, `Tooltip`, `Overlay`, menus | Kit | |
| `Navigator`, deep links, web history | Build | |
| `Hero` and route transitions | Build | |
| `AnimatedContainer`, tweens, springs | Have, thin wrap | `with_animation`, `SpringAnimation` |
| `Transform` on any widget | Gap | Public transforms cover SVGs and paths |
| `GestureDetector`: tap, long press, pinch, fling | Have | |
| Drag and drop | Have | |
| `Semantics` on desktop | Have | `role`, `aria_*`, AccessKit |
| `Semantics` on web and iOS | **Gap** | The first thing we build |
| Material and Cupertino catalogs | Out of scope | One theme-driven catalog instead |
| Hot reload | Have | `dx serve --hot-patch`, native |
| Widget tests | Have | Headless `TestAppContext`, including the semantics tree |
| Android | Gap | Third-party only |
| HTML output, SEO | Not possible | Pixels on a canvas. Use Inertia with React for public pages |
