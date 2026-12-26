//! Opening the window of an app.

use crate::{
    Read, THEME, Theme, View, icons::IconAssets, mount, runtime, widgets::feedback::toast_layer,
};
use gpui::{
    App, AppContext, Bounds, Context, Entity, Global, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, prelude::FluentBuilder, px, size,
};
use gpui_base::TooltipOverlay;
use std::rc::Rc;

pub(crate) const DEFAULT_SIZE: (f32, f32) = (900., 640.);

/// Starts describing an app: `app("Todos").run(todo_app)`. The name is the title of its window.
pub fn app(name: impl Into<String>) -> DesktopApp {
    DesktopApp {
        name: name.into(),
        size: DEFAULT_SIZE,
    }
}

/// An app with one window. Made with [`app`].
#[must_use = "the app starts with .run(root)"]
pub struct DesktopApp {
    name: String,
    size: (f32, f32),
}

impl DesktopApp {
    /// The first size of the window, in pixels.
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.size = (width as f32, height as f32);
        self
    }

    /// Opens the window and runs until it is closed. `root` draws what is in it.
    pub fn run<V: View + 'static>(self, root: fn() -> V) {
        let _claim = runtime::claim_thread();
        gpui_platform::application()
            .with_assets(IconAssets)
            .run(move |cx| {
                set_up(cx);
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
    let font = ui_font(cx);
    let content = cx.new(|_| WindowRoot {
        root: Rc::new(move || root().view()),
        applied_theme: None,
        font,
    });
    gpui_base::Root::new(content, window, cx)
}

/// Draws the app, and above it the toasts and tooltips.
struct WindowRoot {
    root: Rc<dyn Fn() -> crate::AnyView>,
    applied_theme: Option<Theme>,
    /// `None` leaves the choice to GPUI.
    font: Option<SharedString>,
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = runtime::track_view(cx.entity_id(), || THEME.get());
        if self.applied_theme != Some(theme) {
            theme.apply_to_base(cx);
            self.applied_theme = Some(theme);
        }

        let root = self.root.clone();
        div()
            .id("app")
            .when_some(self.font.clone(), |app, font| app.font_family(font))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background.hsla())
            .text_color(theme.text.hsla())
            .text_size(px(14.))
            .child(mount::mount_fn(move |_, _| root()).0)
            .child(mount::mount_fn(|_, _| toast_layer()).0)
            .child(tooltip_overlay(cx))
    }
}
