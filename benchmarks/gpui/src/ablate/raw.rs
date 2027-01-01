//! The raw GPUI steps. `Variant` says how much of what RustyUI emits is copied, without its runtime.

use crate::{
    Variant,
    common::{self, Probe, header_rendered, item_rendered, ui_font},
    variant,
};
use gpui::{
    AnyElement, App, AppContext, Bounds, BoxShadow, ClickEvent, Context, Div, Element, ElementId,
    Entity, FocusHandle, FontWeight, GlobalElementId, InspectorElementId, InteractiveElement,
    IntoElement, LayoutId, ListAlignment, ListState, ParentElement, Pixels, Render, Role,
    SharedString, StatefulInteractiveElement, StyleRefinement, Styled, Window, WindowBounds,
    WindowOptions, div, point, px, rgb, size, transparent_black,
};
use gpui_base::Button;
use std::{cell::RefCell, panic::Location};

/// An element that is only its child, with or without an id: what RustyUI's `Slot`, `MountedWidget`
/// (its id) and `Region` add to the tree.
struct Pass {
    id: Option<ElementId>,
    child: AnyElement,
}

fn pass(id: Option<ElementId>, child: impl IntoElement) -> Pass {
    Pass {
        id,
        child: child.into_any_element(),
    }
}

fn slot(key: impl Into<SharedString>, child: impl IntoElement) -> Pass {
    pass(Some(ElementId::Name(key.into())), child)
}

impl Element for Pass {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        self.id.clone()
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

fn boxed_text(shown: String, named: bool) -> AnyElement {
    let inner = div().min_w_0();
    let inner = if named {
        inner.child(pass(None, gpui::Text::new("text".into(), shown.into())))
    } else {
        inner.child(shown)
    };
    div()
        .min_w_0()
        .child(div().flex().child(inner))
        .into_any_element()
}

fn focus_ring(style: StyleRefinement) -> StyleRefinement {
    let ring = |color: u32, width: f32| {
        let mut ring = BoxShadow::new(px(0.), px(0.), rgb(color).into());
        ring.spread_radius = px(width);
        ring
    };
    style.shadow(vec![ring(0x2563eb, 4.), ring(0xffffff, 2.)])
}

pub struct Item {
    id: usize,
    count: i64,
    /// Only for `RawEqual`: the button takes the keyboard focus.
    focus: Option<FocusHandle>,
}

/// The button of `Raw`, with a label and a click handler.
fn plain_button(
    id: &'static str,
    label: &'static str,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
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
        .on_click(on_click)
        .child(label)
}

/// A card as an app developer writes it in plain GPUI: a column with padding, radius, border and
/// background, a bold title, a muted text and a row of a text and two buttons.
fn card(item: &Item, value: i64, cx: &mut Context<Item>) -> Div {
    let add = cx.listener(|item: &mut Item, _: &ClickEvent, _, cx| {
        item.count += 1;
        cx.notify();
    });
    let reset = cx.listener(|item: &mut Item, _: &ClickEvent, _, cx| {
        item.count = 0;
        cx.notify();
    });
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .gap(px(4.))
        .p(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(0xd4d4d8))
        .bg(rgb(0xf4f4f5))
        .child(
            div()
                .font_weight(FontWeight::BOLD)
                .child(format!("Card {}", item.id)),
        )
        .child(
            div()
                .text_color(rgb(0x5b5b66))
                .child(format!("Opened {value} times")),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .child(format!("Count: {value}"))
                .child(plain_button("add", "Add", add))
                .child(plain_button("reset", "Reset", reset)),
        )
}

impl Render for Item {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.count;
        item_rendered(self.id, value);
        if variant() == Variant::RawCards {
            return card(self, value, cx);
        }
        let press = cx.listener(|item: &mut Item, _: &gpui::ClickEvent, _, cx| {
            item.count += 1;
            cx.notify();
        });
        let row = div().flex().flex_row().gap(px(8.)).p(px(4.));
        let name = format!("Item {}", self.id);
        let number = format!("{value}");
        match variant() {
            Variant::Raw | Variant::RawList => {
                row.flex_none().w_full().child(name).child(number).child(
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
                        .on_click(press)
                        .child("Add"),
                )
            }
            Variant::RawEqual => {
                let focus = self
                    .focus
                    .as_ref()
                    .expect("RawEqual items have a focus handle");
                let disabled = false;
                let button = div()
                    .id("add")
                    .role(Role::Button)
                    .aria_label("Add")
                    .track_focus(focus)
                    .tab_stop(!disabled)
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(0x71717a))
                    .bg(rgb(0xf4f4f5))
                    .text_color(rgb(0x18181b))
                    .focus_visible(focus_ring);
                // Enter and Space on the focused button reach `on_click` in GPUI itself.
                let button = if disabled {
                    button
                        .opacity(0.5)
                        .cursor_not_allowed()
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                } else {
                    button
                        .cursor_pointer()
                        .hover(|style| style.bg(rgb(0xe4e4e7)))
                        .active(|style| style.bg(rgb(0xd4d4d8)))
                        .on_click(press)
                };
                row.flex_none()
                    .w_full()
                    .child(name)
                    .child(number)
                    .child(button.child("Add"))
            }
            Variant::RawBase => row.flex_none().w_full().child(name).child(number).child(
                Button::new("add")
                    .flex_none()
                    .h(px(32.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(0x71717a))
                    .bg(rgb(0xf4f4f5))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0xe4e4e7)))
                    .active(|style| style.bg(rgb(0xd4d4d8)))
                    .on_click(press)
                    .child("Add"),
            ),
            boxes => {
                let named = boxes == Variant::RawNamed;
                let mut button = Button::new("button")
                    .styles(|styles| {
                        styles.disabled(|style| style.opacity(0.5).cursor_not_allowed())
                    })
                    .flex_none()
                    .h(px(32.))
                    .gap(px(6.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(0xa1a1a8))
                    .bg(rgb(0xf4f4f5))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0xe4e4e7)))
                    .active(|style| style.bg(rgb(0xd4d4d8)))
                    .on_click(press);
                if named {
                    button = button
                        .border_color(transparent_black())
                        .text_color(rgb(0x18181b))
                        .focus_visible(focus_ring)
                        .border_color(rgb(0xa1a1a8))
                        .accessibility_label("Add");
                }
                let button = button.child(div().min_w_0().child(div().child("Add")));
                let fit = div().flex().min_w_0().items_end();
                let name = boxed_text(name, named);
                let number = boxed_text(number, named);
                if named {
                    row.child(slot("0", name))
                        .child(slot("1", number))
                        .child(slot("2", fit.child(pass(None, button))))
                } else {
                    row.child(name).child(number).child(fit.child(button))
                }
            }
        }
    }
}

pub struct Screen {
    items: Vec<Entity<Item>>,
    /// Only for `RawList`, with the overdraw of RustyUI's list.
    list: ListState,
    font: SharedString,
}

thread_local! {
    static SCREEN: RefCell<Option<Entity<Screen>>> = const { RefCell::new(None) };
}

fn item_element(item: &Entity<Item>, index: usize) -> AnyElement {
    let view = item.clone();
    let wrapper = || div().flex().flex_none().flex_col();
    match variant() {
        Variant::Raw | Variant::RawBase | Variant::RawEqual | Variant::RawCards => {
            view.into_any_element()
        }
        Variant::RawBoxes => wrapper().child(view).into_any_element(),
        _ => wrapper()
            .child(slot(
                // What `each` inside a tuple of children names the slot: position, order and key.
                format!("1/1:{index}"),
                slot(std::any::type_name::<Item>(), view),
            ))
            .into_any_element(),
    }
}

impl Render for Screen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        header_rendered(0, self.items.len());
        if variant().is_list() {
            let items = self.items.clone();
            return div()
                .size_full()
                .flex()
                .flex_col()
                .font_family(self.font.clone())
                .bg(rgb(0xffffff))
                .text_color(rgb(0x18181b))
                .text_size(px(14.))
                .child(Probe::First)
                .child("Header 0")
                .child(
                    gpui::list(self.list.clone(), move |index, _, _| {
                        items[index].clone().into_any_element()
                    })
                    .flex_1()
                    .min_h_0(),
                )
                .child(Probe::Last);
        }
        let items = div()
            .id("items")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(Probe::Head)
            .children(std::env::var_os("DEPTH").map(|_| crate::Depth))
            .children(
                self.items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| item_element(item, i)),
            )
            .child(Probe::Tail)
            .into_any_element();
        // `DEEP`: the ids RustyUI has above its items, to measure what their depth costs.
        let items = if std::env::var_os("DEEP").is_some() {
            let above = [
                "root",
                "view-4294967299",
                "app",
                "rustyui::mount::mount_fn::FromFn<<rustyui::app::WindowRoot as gpui::element::Render>::render::{{closure}}>",
                "view-4294967300",
                "ablate::rui::ScreenWidget",
                "view-4294967301",
                "2",
                "rustyui::mount::mount_fn::FromFn<<rustyui::widgets::scroll::Scroll as rustyui::view::View>::view::{{closure}}>",
                "view-4294967302",
            ];
            above.iter().rev().fold(items, |child, id| {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(slot(*id, child))
                    .into_any_element()
            })
        } else {
            items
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
            .child("Header 0")
            .child(items)
            .child(Probe::Last)
    }
}

pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
        gpui_base::init(cx);
        let bounds = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(common::WIDTH), px(common::HEIGHT)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        cx.open_window(options, |_, cx| {
            let screen = cx.new(|cx| Screen {
                items: Vec::new(),
                list: ListState::new(0, ListAlignment::Top, px(200.)),
                font: ui_font(cx),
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
        screen.items = ids
            .map(|id| {
                cx.new(|cx| Item {
                    id,
                    count: 0,
                    focus: (variant() == Variant::RawEqual).then(|| cx.focus_handle()),
                })
            })
            .collect();
        screen.list.reset(screen.items.len());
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
