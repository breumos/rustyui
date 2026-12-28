//! Opening the window of an app.

use crate::{
    Read, THEME, Theme, View, icons::IconAssets, input, mount, runtime,
    widgets::feedback::toast_layer,
};
use gpui::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, Global, InteractiveElement, IntoElement,
    KeystrokeEvent, ParentElement, Render, SharedString, Styled, Subscription, TitlebarOptions,
    Window, WindowBounds, WindowOptions, canvas, div, prelude::FluentBuilder, px, size,
};
use gpui_base::TooltipOverlay;
use std::{cell::RefCell, rc::Rc};

pub(crate) const DEFAULT_SIZE: (f32, f32) = (900., 640.);

/// Starts describing an app: `app("Todos").run(todo_app)`. The name is the title of its window.
pub fn app(name: impl Into<String>) -> DesktopApp {
    DesktopApp {
        name: name.into(),
        size: DEFAULT_SIZE,
        reduce_motion: false,
    }
}

/// An app with one window. Made with [`app`].
#[must_use = "the app starts with .run(root)"]
pub struct DesktopApp {
    name: String,
    size: (f32, f32),
    reduce_motion: bool,
}

impl DesktopApp {
    /// The first size of the window, in pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.size = (width as f32, height as f32);
        self
    }

    /// Whether things stand still that would move, for people who get ill from motion or are
    /// distracted by it. A change of a [`transition`](crate::MotionStyle::transition) is then
    /// there at once, and [`Keyframes`](crate::Keyframes) are at their end. Those that repeat
    /// without an end stand still, with the look of the widget itself.
    ///
    /// The setting of the system is not known to the app, so ask for it or offer it yourself.
    ///
    /// ```no_run
    /// # use rustyui::prelude::*;
    /// app("Todos").reduce_motion(true).run(|| text("Hi"));
    /// ```
    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    /// Opens the window and runs until it is closed. `root` draws what is in it.
    pub fn run<V: View + 'static>(self, root: fn() -> V) {
        let _claim = runtime::claim_thread();
        gpui_platform::application()
            .with_assets(IconAssets)
            .run(move |cx| {
                set_up(cx);
                cx.set_reduce_motion(self.reduce_motion);
                cx.on_window_closed(|cx, _| {
                    if cx.windows().is_empty() {
                        cx.quit();
                    }
                })
                .detach();
                self.open_window(root, cx);
            });
    }

    fn open_window<V: View + 'static>(self, root: fn() -> V, cx: &mut App) {
        let (width, height) = self.size;
        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(self.name.into()),
                ..TitlebarOptions::default()
            }),
            ..WindowOptions::default()
        };
        let window = cx.open_window(options, move |window, cx| {
            cx.new(|cx| window_root(root, window, cx))
        });
        cx.spawn(async move |cx| match window.await {
            Ok(_) => cx.update(|cx| cx.activate(true)),
            Err(error) => {
                eprintln!("could not open the window: {error:#}");
                std::process::exit(1);
            }
        })
        .detach();
    }
}

/// Prepares GPUI, `gpui-base` and the runtime. The app and the tests share it.
pub(crate) fn set_up(cx: &mut App) {
    gpui_base::init(cx);
    runtime::install(cx);
    input::set_up(cx);
    let overlay = cx.new(|_| TooltipOverlay::new());
    cx.set_global(Tooltips(overlay));
}

struct Tooltips(Entity<TooltipOverlay>);

impl Global for Tooltips {}

/// The layer that shows tooltips above everything else.
pub(crate) fn tooltip_overlay(cx: &App) -> Entity<TooltipOverlay> {
    cx.global::<Tooltips>().0.clone()
}

/// The first view of a window. The part from `gpui-base` moves the focus on Tab and keeps it
/// inside an open dialog.
pub(crate) fn window_root<V: View + 'static>(
    root: fn() -> V,
    window: &mut Window,
    cx: &mut Context<gpui_base::Root>,
) -> gpui_base::Root {
    let system_font = ui_font(cx);
    let content = cx.new(|_| WindowRoot {
        root: Rc::new(move || root().view()),
        applied_theme: None,
        system_font,
        pressed: Rc::default(),
        keys: None,
    });
    gpui_base::Root::new(content, window, cx)
}

/// Draws the app, and above it the toasts and tooltips.
struct WindowRoot {
    root: Rc<dyn Fn() -> crate::AnyView>,
    applied_theme: Option<Theme>,
    /// For a theme that names no font. `None` leaves the choice to GPUI.
    system_font: Option<SharedString>,
    /// The control that Enter or Space is held down on.
    pressed: Rc<RefCell<Option<FocusHandle>>>,
    /// Listens for Tab and for presses. Started by the first drawing, so that `gpui-base` hears a
    /// key first and scrolls what gets the keyboard into view.
    keys: Option<Subscription>,
}

/// The last [`way_back`] from a control that had the keyboard.
#[derive(Default)]
pub(crate) struct Place(pub(crate) Vec<FocusHandle>);

impl Global for Place {}

/// What has the focus and its neighbours in the order of Tab, as `[it, before, after]`, or nothing.
/// Only GPUI knows them: the focus goes to each and back. Nothing is drawn in between, so nothing
/// hears of it.
pub(crate) fn way_back(window: &mut Window, cx: &mut App) -> Vec<FocusHandle> {
    let Some(current) = window.focused(cx) else {
        return Vec::new();
    };
    let mut back = vec![current.clone()];
    for step in [Window::focus_prev, Window::focus_next] {
        step(window, cx);
        back.extend(window.focused(cx));
        window.focus(&current, cx);
    }
    back
}

/// Keeps the way back from the control that has the keyboard, while it is still there.
fn remember(pressed: &RefCell<Option<FocusHandle>>, window: &mut Window, cx: &mut App) {
    let focused = window.focused(cx);
    let Some(focused) = focused.filter(|focused| focused.is_rendered(window)) else {
        return;
    };
    // GPUI drops a press when the focus moves, even when it comes back. The key going up is when
    // this is made up for.
    if pressed.borrow().as_ref() == Some(&focused) {
        return;
    }
    let place = &cx.default_global::<Place>().0;
    let kept =
        place.first() == Some(&focused) && place.iter().all(|handle| handle.is_rendered(window));
    if !kept {
        let place = way_back(window, cx);
        cx.set_global(Place(place));
    }
}

/// Tab from a control that was removed or disabled goes on from where it was, and not from the
/// start of the window, unless its neighbours are gone too.
fn go_on(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    let key = &event.keystroke;
    let held = key.modifiers.control || key.modifiers.alt || key.modifiers.platform;
    let focused = window.focused(cx);
    if key.key != "tab" || held || focused.is_some_and(|focused| focused.is_rendered(window)) {
        return;
    }
    // Without a focus Tab starts at the first control. From one that is gone it goes nowhere.
    window.blur(cx);
    let place = cx.default_global::<Place>().0.clone();
    let [had, before, after] = &place[..] else {
        return;
    };
    if had.is_rendered(window) {
        return;
    }
    let back = key.modifiers.shift;
    let (behind, ahead) = if back {
        (after, before)
    } else {
        (before, after)
    };
    if behind.is_rendered(window) {
        // One step from the neighbour that was passed already.
        window.focus(behind, cx);
        if back {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
    } else if ahead.is_rendered(window) {
        window.focus(ahead, cx);
    } else {
        return;
    }
    cx.stop_propagation();
}

/// The font of the app on Linux. GPUI asks for one that is rarely installed there, and what it
/// falls back to has no bold.
fn ui_font(cx: &App) -> Option<SharedString> {
    const COMMON: [&str; 7] = [
        "Adwaita Sans",
        "Cantarell",
        "Ubuntu",
        "Inter",
        "Noto Sans",
        "Liberation Sans",
        "DejaVu Sans",
    ];
    if !cfg!(any(target_os = "linux", target_os = "freebsd")) {
        return None;
    }
    let installed = cx.text_system().all_font_names();
    let font = COMMON
        .iter()
        .find(|font| installed.iter().any(|name| name == *font))?;
    Some(SharedString::new_static(font))
}

impl Render for WindowRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        input::start_drawing(window, cx);
        self.keys.get_or_insert_with(|| {
            let (pressed, own) = (self.pressed.clone(), window.window_handle());
            cx.intercept_keystrokes(move |event, window, cx| {
                if window.window_handle() == own {
                    input::hear_key(window, cx);
                    let key = &event.keystroke;
                    let presses = matches!(key.key.as_str(), "enter" | "space");
                    let presses = presses && !key.modifiers.modified();
                    pressed.replace(window.focused(cx).filter(|_| presses));
                    go_on(event, window, cx);
                }
            })
        });
        // After the drawing, which is what knows the order of Tab.
        let pressed = self.pressed.clone();
        let remember = move |window: &mut Window, cx: &mut App| {
            remember(&pressed, window, cx);
        };
        window.defer(cx, remember.clone());
        let pressed = self.pressed.clone();

        let theme = runtime::track_view(cx.entity_id(), || THEME.get());
        if self.applied_theme != Some(theme) {
            theme.apply_to_base(cx);
            self.applied_theme = Some(theme);
        }

        let font = if theme.font.is_empty() {
            self.system_font.clone()
        } else {
            Some(SharedString::new_static(theme.font))
        };
        let root = self.root.clone();
        div()
            .id("app")
            .capture_key_up(move |_, window, cx| {
                if pressed.take().is_some() {
                    window.defer(cx, remember.clone());
                }
            })
            .when_some(font, |app, font| app.font_family(font))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background.hsla())
            .text_color(theme.text.hsla())
            .text_size(px(theme.text_size))
            // The first child, so that it hears of the pointer before all others.
            .child(canvas(|_, _, _| {}, |_, (), window, _| input::hear_pointer(window)).absolute())
            .child(mount::mount_fn(move |_, _| root()).0)
            .child(mount::mount_fn(|_, _| toast_layer()).0)
            .child(tooltip_overlay(cx))
    }
}
