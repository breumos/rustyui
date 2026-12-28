//! A box that scrolls its children, with its keys and scrollbar.

use super::{
    cover::covered_if,
    lanes::{Vertical, along, in_vertical},
    scrollbar::{keep_in_view, keep_wheel, scroll_bar},
    shared::{RING, ROOM, keys_ring, native, pixels, use_native},
};
use crate::{
    AnyView, Children, IntoChildren, IntoText, Style, View,
    order::at_index,
    style::{
        StyleData,
        layout::held,
        states::{More, Room, Stated},
    },
    view::raw_in,
};
use gpui::{
    App, Axis, Bounds, DefiniteLength, Div, Element, ElementId, EntityId, FocusHandle,
    GlobalElementId, Hitbox, InspectorElementId, InteractiveElement, KeyDownEvent, Keystroke,
    LayoutId, ParentElement, Pixels, Position, Role, ScrollHandle, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, canvas, div, point, px,
};
use gpui_base::{A11yDisabledExt, ScrollbarAxis};
use std::{
    cell::{Cell, RefCell},
    panic::Location,
    rc::Rc,
};

/// How far one arrow key press scrolls.
pub(super) const LINE: f32 = 40.;

/// Scrolls its children when they do not fit. Give it a height, or `.grow()` in a bounded parent.
///
/// When they do not fit it also scrolls with the arrow keys, Page Up, Page Down, Home and End,
/// except while a text field in it has the keyboard. Tab stops at it only if nothing inside takes
/// the keyboard.
pub fn scroll(children: impl IntoChildren) -> Scroll {
    let mut style = Box::<StyleData>::default();
    style.write().flex().flex_col().min_w_0().min_h_0();
    Scroll {
        style,
        children: children.into_children(),
        horizontal: false,
        label: None,
    }
}

/// Made with [`scroll`].
#[must_use = "a layout is only drawn when it is returned or placed inside another widget"]
pub struct Scroll {
    style: Box<StyleData>,
    children: Children,
    horizontal: bool,
    label: Option<String>,
}

impl Scroll {
    /// Names the area for screen readers.
    pub fn label<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.label = Some(text.into_text());
        self
    }

    /// Scrolls sideways, with the children side by side.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }
}

impl Style for Scroll {
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.style
    }
}

impl View for Scroll {
    fn view(self) -> AnyView {
        let Self {
            mut style,
            children,
            horizontal,
            label,
        } = self;
        style.settle();
        let index = style.index();
        let states = style.rare().map(|it| it.states.clone());
        let mut frame = div();
        *frame.style() = std::mem::take(&mut style.base);
        at_index(
            native(move |window, cx| {
                scrolling(
                    frame,
                    children,
                    horizontal,
                    label,
                    states.as_ref(),
                    window,
                    cx,
                )
            }),
            index,
        )
    }
}

/// The part of a [`scroll`] that needs the window: its position, its keys and its scrollbar.
fn scrolling(
    mut frame: Div,
    children: Children,
    horizontal: bool,
    label: Option<String>,
    states: Option<&More>,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    // Kept here, so the position survives when the content is drawn again.
    let handle = use_native(ScrollHandle::new);
    let focus = use_native(|| cx.focus_handle());
    pass_focus_on(&focus, window, cx);
    // From the last drawing. The canvas below asks for another one if it was wrong.
    let overflows = overflows(&handle, horizontal);
    let nested = in_vertical();
    let view = window.current_view();

    let style = frame.style();
    style.flex_shrink = style.flex_shrink.or(held(style));
    // In a frame of a known length the basis is 0 and the area grows to fill it. Only in a frame of
    // no length does a basis that is a part of the frame count as the content's size, so the area
    // is as long as its content.
    let area = div().id("area").flex().flex_1().min_w_0().min_h_0();
    let mut area = area.track_scroll(&handle);
    // A wheel that reads down a page must not push a horizontal scroll in it sideways.
    // Shift turns the wheel sideways, as in a browser.
    if nested || !horizontal {
        area = area.restrict_scroll_to_axis();
    }
    let (area, record) = wheel_stays(area, &handle);
    let (area, axis) = if horizontal {
        (
            area.flex_row().overflow_x_scroll(),
            ScrollbarAxis::Horizontal,
        )
    } else {
        (area.flex_col().overflow_y_scroll(), ScrollbarAxis::Vertical)
    };
    let room = Room::default();
    let area = Area {
        area,
        room: room.clone(),
        children,
        axis: if horizontal {
            Axis::Horizontal
        } else {
            Axis::Vertical
        },
    };
    let filled = frame.style().background.is_some();
    let in_flow = frame.style().position != Some(Position::Absolute);
    let measured = handle.clone();
    let watch = canvas(
        move |_, window, cx| {
            record();
            if overflows != self::overflows(&measured, horizontal) {
                window.defer(cx, move |_, cx| cx.notify(view));
            }
        },
        |_, (), _, _| {},
    );
    let mut frame = frame
        .id("scroll")
        .child(area)
        .child(watch.absolute())
        .child(scroll_bar(axis, &handle));
    if let Some(label) = label {
        frame = frame.role(Role::ScrollView).aria_label(label);
    }
    if overflows || focus.is_focused(window) {
        let keys = scroll_keys(focus.clone(), handle.clone(), horizontal, nested, view);
        frame = frame
            .role(Role::ScrollView)
            .track_focus(&focus.tab_stop(overflows))
            .on_key_down(keys);
        frame = keys_ring(frame, window, cx);
    }
    let frame = keep_in_view(frame, handle, axis);
    // Tells a scroll around this one where to look when this one gets the keyboard.
    let frame = frame.a11y_disabled(false);
    let frame = Stated::around(frame, states, room);
    let frame = covered_if(filled, frame);
    if horizontal {
        raw_in(along(true, frame.0), in_flow)
    } else {
        raw_in(Vertical::new(frame.0), in_flow)
    }
}

/// The box in a [`scroll`] that moves, with the children in it. A `div` would lay them out one by
/// one, and not as [`Children::request_layout`] does.
struct Area {
    area: Stateful<Div>,
    /// The space around and between the children, which scrolls with them. It is set on the frame.
    room: Room,
    children: Children,
    /// Which way they go.
    axis: Axis,
}

impl Element for Area {
    type RequestLayoutState = ();
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.area)
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.area.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let (children, axis) = (&mut self.children, self.axis);
        let area = self.area.interactivity();
        let room = self.room.take();
        area.base_style.padding = room.padding;
        area.base_style.gap = room.gap;
        area.base_style.align_items = room.align_items;
        reach_out(&mut area.base_style, axis == Axis::Horizontal);
        let layout = area.request_layout(id, inspector, window, cx, |style, window, cx| {
            // As items they overflow. Without that they would shrink.
            children.request_layout(Some(axis), window, cx);
            window.request_layout(style, children.layouts(), cx)
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        let children = &mut self.children;
        let content = children
            .layouts()
            .map(|child| window.layout_bounds(child))
            .reduce(|all, child| all.union(&child))
            .map_or(bounds.size, |all| all.size);
        self.area.interactivity().prepaint(
            id,
            inspector,
            bounds,
            content,
            window,
            cx,
            |_, offset, hitbox, window, cx| {
                window.with_element_offset(offset, |window| {
                    children.prepaint(window, cx);
                });
                hitbox
            },
        )
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (children, hitbox) = (&mut self.children, hitbox.as_ref());
        self.area.interactivity().paint(
            id,
            inspector,
            bounds,
            hitbox,
            window,
            cx,
            |_, window, cx| children.paint(window, cx),
        );
    }
}

/// The area clips what it holds. It reaches out of the frame far enough to keep the focus ring
/// of a control at its edge whole, with room for the scrollbar, and the content stays where it was.
fn reach_out(area: &mut StyleRefinement, horizontal: bool) {
    for (padding, margin) in [
        (&mut area.padding.top, &mut area.margin.top),
        (&mut area.padding.right, &mut area.margin.right),
        (&mut area.padding.bottom, &mut area.margin.bottom),
        (&mut area.padding.left, &mut area.margin.left),
    ] {
        // A part of the parent is not known here, and is taken to be enough.
        let Some(own) = known(*padding) else {
            continue;
        };
        *margin = Some((own - px(RING)).min(px(0.)).into());
        *padding = Some(own.max(px(RING)).into());
    }
    // Room for the scrollbar, so it does not cover the content.
    let side = if horizontal {
        &mut area.padding.bottom
    } else {
        &mut area.padding.right
    };
    if known(*side).is_some_and(|own| own < px(ROOM)) {
        // What the area reaches out by is part of the room.
        let out = if horizontal {
            &mut area.margin.bottom
        } else {
            &mut area.margin.right
        };
        *out = Some(px(0.).into());
        *side = Some(px(ROOM).into());
    }
}

/// Keeps the wheel to `area` while it moves. The function that comes with it records where the area
/// is, and is to be called at each drawing.
fn wheel_stays(area: Stateful<Div>, handle: &ScrollHandle) -> (Stateful<Div>, impl Fn() + use<>) {
    // How far the area was scrolled, within its ends. A wheel can push it past them until the next
    // drawing.
    let handle = handle.clone();
    let at = Rc::new(move || {
        let (at, max) = (handle.offset(), handle.max_offset());
        point(at.x.clamp(-max.x, px(0.)), at.y.clamp(-max.y, px(0.)))
    });
    let seen = Rc::new(Cell::new(point(px(0.), px(0.))));
    let area = keep_wheel(area, {
        let (seen, at) = (seen.clone(), at.clone());
        move || seen.replace(at()) != at()
    });
    (area, move || seen.set(at()))
}

/// Scrolls with the keys while the scroll, or a control in it, has the keyboard.
fn scroll_keys(
    focus: FocusHandle,
    handle: ScrollHandle,
    horizontal: bool,
    nested: bool,
    view: EntityId,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        // In a page, keys from a control inside only move a horizontal scroll sideways. The
        // others are for the page.
        let all = focus.is_focused(window) || !(horizontal && nested);
        if scroll_with_key(&handle, event, horizontal, all) {
            cx.notify(view);
            cx.stop_propagation();
        }
    }
}

fn overflows(handle: &ScrollHandle, horizontal: bool) -> bool {
    let max = handle.max_offset();
    (if horizontal { max.x } else { max.y }) > px(0.)
}

/// Scrolls for a key and returns whether anything moved, so that a key at the end goes on to a
/// scroll around this one. Without `all`, only the arrows along the scroll count.
pub(super) fn scroll_with_key(
    handle: &ScrollHandle,
    event: &KeyDownEvent,
    horizontal: bool,
    all: bool,
) -> bool {
    if event.keystroke.modifiers.modified() {
        return false;
    }
    let (mut offset, max, size) = (handle.offset(), handle.max_offset(), handle.bounds().size);
    let (at, max, page, back, forth) = if horizontal {
        (&mut offset.x, max.x, size.width * 0.9, "left", "right")
    } else {
        (&mut offset.y, max.y, size.height * 0.9, "up", "down")
    };
    // The offset goes down from zero.
    let to = match event.keystroke.key.as_str() {
        key if key == back => *at + px(LINE),
        key if key == forth => *at - px(LINE),
        "pageup" if all => *at + page,
        "pagedown" if all => *at - page,
        "home" if all => px(0.),
        "end" if all => -max,
        _ => return false,
    }
    .clamp(-max, px(0.));
    if to == *at {
        return false;
    }
    *at = to;
    handle.set_offset(offset);
    true
}

/// A scroll with controls in it is not a stop of its own: Tab and Shift+Tab go on through it.
fn pass_focus_on(focus: &FocusHandle, window: &mut Window, cx: &mut App) {
    // At the last drawing: whether the scroll itself had the keyboard, and what inside it had it.
    let seen = use_native(Rc::<RefCell<(bool, Option<FocusHandle>)>>::default);
    let own = focus.is_focused(window);
    let inside = window
        .focused(cx)
        .filter(|_| !own && focus.contains_focused(window, cx));
    let (had_own, last) = seen.replace((own, inside));
    // A click is not on the way anywhere.
    if !own || had_own || !window.last_input_was_keyboard() {
        return;
    }
    let focus = focus.clone();
    window.defer(cx, move |window, cx| {
        // GPUI does not say whether anything in here is a stop. Going to the next one does.
        window.focus_next(cx);
        let first = window.focused(cx);
        let passes = !focus.is_focused(window) && focus.contains_focused(window, cx);
        window.focus(&focus, cx);
        if passes {
            // Coming from the first control inside is going back. App key observers see this key:
            // only a key makes `gpui-base` scroll the control into view.
            let key = if last.is_some() && last == first {
                "shift-tab"
            } else {
                "tab"
            };
            let key = Keystroke::parse(key).expect("a key");
            window.dispatch_keystroke(key, cx);
        }
    });
}

/// A length in pixels, where none is 0. Not known for a part of the parent.
fn known(length: Option<DefiniteLength>) -> Option<Pixels> {
    length.map_or(Some(px(0.)), pixels)
}
