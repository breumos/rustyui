//! The same screen in plain GPUI: one entity view per item. `Kind::Cached` caches the item views.

use crate::common::{self, Kind, Probe, ROW, header_rendered, item_rendered, setup, ui_font};
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Entity, Global, InteractiveElement, IntoElement,
    ParentElement, Render, Role, SharedString, StatefulInteractiveElement, StyleRefinement, Styled,
    Window, WindowBounds, WindowOptions, div, point, px, rgb, size, uniform_list,
};
use std::cell::RefCell;

/// The value that every item adds to its own count.
struct Shared(i64);

impl Global for Shared {}

pub struct Item {
    id: usize,
    count: i64,
}

impl Item {
    fn new(id: usize, cx: &mut Context<Self>) -> Self {
        cx.observe_global::<Shared>(|_, cx| cx.notify()).detach();
        Self { id, count: 0 }
    }
}

impl Render for Item {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.count + cx.global::<Shared>().0;
        item_rendered(self.id, value);
        div()
            .flex()
            .flex_row()
            .flex_none()
            .w_full()
            .gap(px(8.))
            .p(px(4.))
            .child(format!("Item {}", self.id))
            .child(format!("{value}"))
            .child(
                div()
                    .id("add")
                    .role(Role::Button)
                    .aria_label("Add")
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(0x71717a))
                    .bg(rgb(0xf4f4f5))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0xe4e4e7)))
                    .active(|style| style.bg(rgb(0xd4d4d8)))
                    .on_click(cx.listener(|item, _, _, cx| {
                        item.count += 1;
                        cx.notify();
                    }))
                    .child("Add"),
            )
    }
}

pub struct Screen {
    header: u32,
    pub items: Vec<Entity<Item>>,
    font: SharedString,
}

thread_local! {
    static SCREEN: RefCell<Option<Entity<Screen>>> = const { RefCell::new(None) };
}

fn item_element(item: &Entity<Item>) -> AnyElement {
    if setup().kind == Kind::Cached {
        // A cached view is not measured, so its size is given here.
        let style = StyleRefinement::default().w_full().h(px(ROW)).flex_none();
        item.clone().cached(style).into_any_element()
    } else {
        item.clone().into_any_element()
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        header_rendered(self.header, self.items.len());
        let items = if setup().virtual_list {
            uniform_list(
                "items",
                self.items.len(),
                cx.processor(|screen, range: std::ops::Range<usize>, _, _| {
                    screen.items[range]
                        .iter()
                        .map(item_element)
                        .collect::<Vec<_>>()
                }),
            )
            .flex_1()
            .min_h_0()
            .into_any_element()
        } else {
            div()
                .id("items")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(Probe::Head)
                .children(self.items.iter().map(item_element))
                .child(Probe::Tail)
                .into_any_element()
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .font_family(self.font.clone())
            .bg(rgb(0xffffff))
            .text_color(rgb(0x18181b))
            .text_size(px(14.))
            .child(Probe::First)
            .child(format!("Header {}", self.header))
            .child(items)
            .child(Probe::Last)
    }
}

pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        cx.set_global(Shared(0));
        let bounds = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(common::WIDTH), px(common::HEIGHT)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        cx.open_window(options, |_, cx| {
            let screen = cx.new(|cx| {
                let setup = setup();
                let full = setup.virtual_list || !setup.drive;
                Screen {
                    header: 0,
                    items: (0..if full { setup.n } else { 0 })
                        .map(|id| cx.new(|cx| Item::new(id, cx)))
                        .collect(),
                    font: ui_font(cx),
                }
            });
            SCREEN.set(Some(screen.clone()));
            screen
        })
        .detach();
    });
}

fn open_screen() -> Entity<Screen> {
    SCREEN.with_borrow(|screen| screen.clone().expect("the screen is open"))
}

pub fn set_ids(ids: std::ops::Range<usize>, cx: &mut App) {
    open_screen().update(cx, |screen, cx| {
        screen.items = ids.map(|id| cx.new(|cx| Item::new(id, cx))).collect();
        cx.notify();
    });
}

pub fn remove(at: usize, cx: &mut App) {
    open_screen().update(cx, |screen, cx| {
        screen.items.remove(at);
        cx.notify();
    });
}

pub fn insert(at: usize, id: usize, cx: &mut App) {
    open_screen().update(cx, |screen, cx| {
        let item = cx.new(|cx| Item::new(id, cx));
        screen.items.insert(at, item);
        cx.notify();
    });
}

pub fn bump_one(at: usize, cx: &mut App) {
    let item = open_screen().read(cx).items[at].clone();
    item.update(cx, |item, cx| {
        item.count += 1;
        cx.notify();
    });
}

pub fn bump_header(cx: &mut App) {
    open_screen().update(cx, |screen, cx| {
        screen.header += 1;
        cx.notify();
    });
}

pub fn bump_all(cx: &mut App) {
    cx.global_mut::<Shared>().0 += 1;
}
