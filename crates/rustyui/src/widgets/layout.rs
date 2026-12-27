//! Widgets that place other widgets.

use super::{
    cover::{cover, covered_if, layer},
    shared::{RING, ROOM, focus_ring, keep_in_view, keep_wheel, native, scroll_bar, use_native},
};
use crate::{
    Align, AnyView, Children, IntoChildren, IntoText, Justify, Read, Style, THEME, View,
    mount::{Placed, Spot, lay_out_at, placed},
    raw,
};
use gpui::{
    AnyElement, App, Axis, Bounds, DefiniteLength, Div, Element, ElementId, EntityId, FocusHandle,
    GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, Keystroke,
    LayoutId, ParentElement, Pixels, Role, ScrollHandle, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, canvas, div, point, px,
};
use gpui_base::{A11yDisabledExt, ScrollbarAxis};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// How far one arrow key press scrolls.
pub(super) const LINE: f32 = 40.;

thread_local! {
    /// Whether what is being laid out is in a scroll that goes up and down.
    static IN_VERTICAL: Cell<bool> = const { Cell::new(false) };
    /// Whether what is being laid out stands side by side with its siblings.
    static IN_ROW: Cell<bool> = const { Cell::new(false) };
}

/// Places children below each other.
pub fn column(children: impl IntoChildren) -> Layout {
    Layout::new(Arrangement::Column, children)
}

/// Places children side by side.
pub fn row(children: impl IntoChildren) -> Layout {
    Layout::new(Arrangement::Row, children)
}

/// Places children on top of each other. The last one is on top, and the first one sets the size.
pub fn stack(children: impl IntoChildren) -> Layout {
    Layout::new(Arrangement::Stack, children)
}

enum Arrangement {
    Column,
    Row,
    Stack,
}

/// A [`column()`], [`row`] or [`stack`].
#[must_use = "a layout is only drawn when it is returned or placed inside another widget"]
pub struct Layout {
    arrangement: Arrangement,
    frame: Div,
    children: Children,
}

impl Layout {
    fn new(arrangement: Arrangement, children: impl IntoChildren) -> Self {
        let frame = match arrangement {
            Arrangement::Column => div().flex().flex_col(),
            Arrangement::Row => div().flex().flex_row(),
            Arrangement::Stack => div(),
        };
        Self {
            arrangement,
            frame,
            children: children.into_children(),
        }
    }
}

impl Layout {
    /// Where the children stand across the layout: left to right in a column, top to bottom in a
    /// row. Without this they are stretched. It does nothing on a [`stack`].
    pub fn align(mut self, align: Align) -> Self {
        self.frame = match align {
            Align::Start => self.frame.items_start(),
            Align::Center => self.frame.items_center(),
            Align::End => self.frame.items_end(),
            Align::Stretch => self.frame.items_stretch(),
        };
        self
    }

    /// Where the children stand along the layout: top to bottom in a column, left to right in a
    /// row. It shows only where the layout is larger than its children. It does nothing on a
    /// [`stack`].
    pub fn justify(mut self, justify: Justify) -> Self {
        self.frame = match justify {
            Justify::Start => self.frame.justify_start(),
            Justify::Center => self.frame.justify_center(),
            Justify::End => self.frame.justify_end(),
            Justify::Between => self.frame.justify_between(),
        };
        self
    }

    /// Starts a new line, or a new column, with the children that do not fit. It does nothing on a
    /// [`stack`].
    pub fn wrap(mut self) -> Self {
        self.frame = self.frame.flex_wrap();
        self
    }
}

impl Style for Layout {
    fn map_frame(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.frame = f(self.frame);
        self
    }
}

impl View for Layout {
    fn view(mut self) -> AnyView {
        // A background shows the whole box.
        let filled = self.frame.style().background.is_some();
        let children = self.children.into_elements();
        let frame = match self.arrangement {
            Arrangement::Column | Arrangement::Row => self.frame.children(children),
            Arrangement::Stack => {
                let layers = children.enumerate().map(|(index, child)| {
                    if index == 0 {
                        div().child(child)
                    } else {
                        // Without this, a press would also reach what the child covers.
                        div().absolute().inset_0().child(layer(child))
                    }
                });
                // The inner box keeps every layer inside the padding.
                self.frame
                    .child(div().relative().size_full().children(layers))
            }
        };
        let element = Arranged {
            frame,
            in_row: matches!(self.arrangement, Arrangement::Row),
            // The cover is told where it stands, and this is all that is in it.
            spot: filled.then_some(Spot::ONLY),
        };
        if filled {
            raw(cover(element))
        } else {
            placed(element)
        }
    }
}

/// The box of a [`Layout`], with its children in it.
struct Arranged {
    frame: Div,
    in_row: bool,
    spot: Option<Spot>,
}

impl Placed for Arranged {
    fn place(&mut self, spot: Spot) {
        self.spot = Some(spot);
    }
}

impl Element for Arranged {
    type RequestLayoutState = <Div as Element>::RequestLayoutState;
    type PrepaintState = <Div as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        if self.spot.is_some_and(|spot| spot.item.is_some()) {
            let style = self.frame.style();
            (style.flex_grow, style.flex_shrink) = (Some(0.), Some(0.));
            style.flex_basis = Some(gpui::Length::Auto);
        }
        let outer = IN_ROW.replace(self.in_row);
        let laid_out = lay_out_at(self.spot, window, |window| {
            self.frame.request_layout(None, None, window, cx)
        });
        IN_ROW.set(outer);
        laid_out
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.frame.prepaint(None, None, bounds, state, window, cx)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.frame
            .paint(None, None, bounds, state, hitbox, window, cx);
    }
}

/// Scrolls its children when they do not fit. Give it a height, or `.grow()` in a bounded parent.
///
/// When they do not fit it also scrolls with the arrow keys, Page Up, Page Down, Home and End,
/// except while a text field in it has the keyboard. Tab stops at it only if nothing inside takes
/// the keyboard.
pub fn scroll(children: impl IntoChildren) -> Scroll {
    Scroll {
        frame: div().flex().flex_col().min_w_0().min_h_0(),
        children: children.into_children(),
        horizontal: false,
        label: None,
    }
}

/// Made with [`scroll`].
#[must_use = "a layout is only drawn when it is returned or placed inside another widget"]
pub struct Scroll {
    frame: Div,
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
    fn map_frame(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.frame = f(self.frame);
        self
    }
}

impl View for Scroll {
    fn view(self) -> AnyView {
        let Self {
            mut frame,
            children,
            horizontal,
            label,
        } = self;
        // As items they overflow. Without that they would shrink.
        let items = children.into_items(if horizontal {
            Axis::Horizontal
        } else {
            Axis::Vertical
        });

        // The space around and between the children scrolls with them.
        let mut area = div().id("area").flex().flex_auto().min_w_0().min_h_0();
        let style = frame.style();
        area.style().padding = std::mem::take(&mut style.padding);
        area.style().gap = std::mem::take(&mut style.gap);
        area.style().align_items = style.align_items.take();
        reach_out(area.style(), horizontal);

        let area = area.children(items);
        native(move |window, cx| scrolling(frame, area, horizontal, label, window, cx))
    }
}

/// The part of a [`scroll`] that needs the window: its position, its keys and its scrollbar.
fn scrolling(
    mut frame: Div,
    area: Stateful<Div>,
    horizontal: bool,
    label: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    // Kept here, so the position survives when the content is drawn again.
    let handle = use_native(ScrollHandle::new);
    let focus = use_native(|| cx.focus_handle());
    pass_focus_on(&focus, window, cx);
    // From the last drawing. The canvas below asks for another one if it was wrong.
    let overflows = overflows(&handle, horizontal);
    let nested = IN_VERTICAL.get();
    let view = window.current_view();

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
    let filled = frame.style().background.is_some();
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
        .relative()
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
            .focus_visible(focus_ring)
            .on_key_down(keys);
    }
    let frame = keep_in_view(frame, handle, axis);
    // Tells a scroll around this one where to look when this one gets the keyboard.
    let frame = frame.a11y_disabled(false);
    let frame = covered_if(filled, frame);
    if horizontal {
        raw(along(true, frame.0))
    } else {
        raw(Vertical(frame.0))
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
        let own = pixels(*padding);
        if own < px(RING) {
            *padding = Some(px(RING).into());
            *margin = Some((own - px(RING)).into());
        }
    }
    // Room for the scrollbar, so it does not cover the content.
    let side = if horizontal {
        &mut area.padding.bottom
    } else {
        &mut area.padding.right
    };
    if pixels(*side) < px(ROOM) {
        // What the area reaches out by is part of the room.
        let out = if horizontal {
            &mut area.margin.bottom
        } else {
            &mut area.margin.right
        };
        *out = None;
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

/// Marks what is in something that scrolls up and down, while it is laid out.
pub(super) struct Vertical(pub(super) AnyElement);

impl Element for Vertical {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let outer = IN_VERTICAL.replace(true);
        let outer_row = IN_ROW.replace(false);
        let layout = self.0.request_layout(window, cx);
        IN_VERTICAL.set(outer);
        IN_ROW.set(outer_row);
        (layout, ())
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
        self.0.prepaint(window, cx);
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
        self.0.paint(window, cx);
    }
}

/// Lays out `child` as standing in a row, or not.
pub(super) fn along(row: bool, child: impl IntoElement + 'static) -> Along {
    Along(Some(Box::new(move |_| (row, child.into_any_element()))))
}

/// A control with `.grow()`. In a row it takes the free room. Elsewhere it takes only the width, if
/// it has none of its own, so that it keeps its height.
pub(super) fn grown(control: impl Styled + IntoElement + 'static, own_width: bool) -> Along {
    Along(Some(Box::new(move |in_row| {
        let control = if in_row {
            control.flex_1()
        } else if own_width {
            control
        } else {
            control.w_full()
        };
        (in_row, control.into_any_element())
    })))
}

/// Told whether it stands in a row, gives whether its child does, and the child.
type Arrange = Box<dyn FnOnce(bool) -> (bool, AnyElement)>;

/// An element that is made while it is laid out, when it is known what it stands in.
pub(super) struct Along(Option<Arrange>);

impl Element for Along {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, AnyElement) {
        let outer = IN_ROW.get();
        let make = self.0.take().expect("an element is laid out once");
        let (row, mut child) = make(outer);
        IN_ROW.set(row);
        let layout = child.request_layout(window, cx);
        IN_ROW.set(outer);
        (layout, child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut AnyElement,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

/// A length that was set in pixels, or none.
fn pixels(length: Option<DefiniteLength>) -> Pixels {
    length.map_or(px(0.), |length| length.to_pixels(px(0.).into(), px(0.)))
}

/// Takes the free space, and so pushes its siblings apart.
pub fn spacer() -> AnyView {
    raw(div().flex_1())
}

/// A line between things.
pub fn divider() -> Divider {
    Divider { vertical: false }
}

/// Made with [`divider`].
#[must_use = "a divider is only drawn when it is returned or placed inside another widget"]
pub struct Divider {
    vertical: bool,
}

impl Divider {
    /// A line from top to bottom, for use in a row.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
}

impl View for Divider {
    fn view(self) -> AnyView {
        // `self_stretch` also fills the line in a layout that centers its children.
        let line = div()
            .flex_none()
            .self_stretch()
            .bg(THEME.get().border.hsla());
        raw(cover(if self.vertical {
            line.w(px(1.))
        } else {
            line.h(px(1.))
        }))
    }
}
