//! Widgets that place other widgets.

use super::{
    cover::{cover, covered_if, layer},
    frame::Frame,
    shared::{RING, ROOM, focus_ring, keep_in_view, keep_wheel, native, scroll_bar, use_native},
};
use crate::{
    Align, AnyView, Children, IntoChildren, IntoText, Justify, Read, Style, THEME, View,
    mount::{Placed, Spot, Steps, placed},
    raw,
    style::{
        StyleData,
        states::{Looks, More, Stated},
        write,
    },
};
use gpui::{
    AnyElement, App, Axis, Bounds, DefiniteLength, Div, Element, ElementId, EntityId, FocusHandle,
    GlobalElementId, Hitbox, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent,
    Keystroke, LayoutId, ParentElement, Pixels, Role, ScrollHandle, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, canvas, div, point, px,
};
use gpui_base::{A11yDisabledExt, ScrollbarAxis, layer_priority};
use std::{
    cell::{Cell, RefCell},
    panic::Location,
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
    style: Box<StyleData>,
    children: Children,
}

impl Layout {
    fn new(arrangement: Arrangement, children: impl IntoChildren) -> Self {
        let mut style = Box::<StyleData>::default();
        let it = style.write();
        match arrangement {
            Arrangement::Column => it.flex().flex_col(),
            Arrangement::Row => it.flex().flex_row(),
            Arrangement::Stack => it,
        };
        Self {
            arrangement,
            style,
            children: children.into_children(),
        }
    }
}

impl Layout {
    /// Where the children stand across the layout: left to right in a column, top to bottom in a
    /// row. Without this they are stretched. It does nothing on a [`stack`].
    pub fn align(self, align: Align) -> Self {
        write(self, |it| match align {
            Align::Start => it.items_start(),
            Align::Center => it.items_center(),
            Align::End => it.items_end(),
            Align::Stretch => it.items_stretch(),
            Align::Baseline => it.items_baseline(),
        })
    }

    /// Where the children stand along the layout: top to bottom in a column, left to right in a
    /// row. It shows only where the layout is larger than its children. It does nothing on a
    /// [`stack`].
    pub fn justify(self, justify: Justify) -> Self {
        write(self, |it| match justify {
            Justify::Start => it.justify_start(),
            Justify::Center => it.justify_center(),
            Justify::End => it.justify_end(),
            Justify::Between => it.justify_between(),
            Justify::Around => it.justify_around(),
            Justify::Evenly => it.justify_evenly(),
        })
    }

    /// Starts a new line, or a new column, with the children that do not fit. It does nothing on a
    /// [`stack`].
    pub fn wrap(self) -> Self {
        write(self, |it| it.flex_wrap())
    }
}

impl Style for Layout {
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.style
    }
}

impl View for Layout {
    fn view(self) -> AnyView {
        let (row, children) = match self.arrangement {
            Arrangement::Column => (false, self.children),
            Arrangement::Row => (true, self.children),
            Arrangement::Stack => {
                let children = self.children.into_elements().enumerate();
                let layers = children.map(|(index, child)| {
                    if index == 0 {
                        div().child(child)
                    } else {
                        // Without this, a press would also reach what the child covers.
                        div().absolute().inset_0().child(layer(child))
                    }
                });
                // The inner box keeps every layer inside the padding.
                let layers = raw(div().relative().size_full().children(layers));
                (false, layers.into_children())
            }
        };
        let z = z_index(&self.style);
        raised(placed(Frame::new(self.style, row, children)), z)
    }
}

/// The most a [`z_index`](crate::LayoutStyle::z_index) counts. Popups of the library start above it.
const MOST_Z: u16 = 99;

/// What `style` has for [`z_index`](crate::LayoutStyle::z_index).
pub(super) fn z_index(style: &StyleData) -> Option<u16> {
    style.rare().and_then(|more| more.layout.z)
}

/// The view in the layer that `z` asks for, or the view itself.
#[inline]
pub(super) fn raised(view: AnyView, z: Option<u16>) -> AnyView {
    match z.filter(|&z| z > 0) {
        Some(z) => in_layer(view, z),
        None => view,
    }
}

#[inline(never)]
fn in_layer(view: AnyView, z: u16) -> AnyView {
    let AnyView(child, steps) = view;
    placed(Raised {
        child: Some(child),
        steps,
        z: z.min(MOST_Z),
        priority: 0,
    })
}

/// Lays out in its place as its child does, and draws the child later, above the elements that are
/// not raised. What is in it keeps the pointer from what is under it, as the upper layer of a
/// [`stack`] does.
struct Raised {
    child: Option<AnyElement>,
    steps: &'static Steps,
    z: u16,
    priority: usize,
}

impl Placed for Raised {
    fn place(&mut self, spot: Spot) {
        if let Some(child) = &mut self.child {
            (self.steps.place)(child, spot);
        }
    }
}

impl Element for Raised {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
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
        // Inside a dialog the layer is above the dialog, and below what the dialog opens.
        self.priority = layer_priority(usize::from(self.z));
        let child = self
            .child
            .take()
            .expect("a raised element is laid out once");
        let mut region = layer(child).into_any_element();
        let layout = region.request_layout(window, cx);
        self.child = Some(region);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let child = self.child.take().expect("a raised element is drawn once");
        window.defer_draw(child, window.element_offset(), self.priority, None);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// Runs `f`, which lays out the children of a box, as standing in a row or not.
pub(super) fn side_by_side<R>(row: bool, f: impl FnOnce() -> R) -> R {
    let outer = IN_ROW.replace(row);
    let result = f();
    IN_ROW.set(outer);
    result
}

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
        let z = z_index(&style);
        let states = style.rare().map(|it| it.states.clone());

        // The space around and between the children scrolls with them.
        let mut area = div().id("area").flex().flex_auto().min_w_0().min_h_0();
        let style = &mut style.base;
        area.style().padding = std::mem::take(&mut style.padding);
        area.style().gap = std::mem::take(&mut style.gap);
        area.style().align_items = style.align_items.take();
        reach_out(area.style(), horizontal);

        let mut frame = div();
        *frame.style() = std::mem::take(style);
        raised(
            native(move |window, cx| {
                scrolling(
                    frame,
                    (area, children),
                    horizontal,
                    label,
                    states.as_ref(),
                    window,
                    cx,
                )
            }),
            z,
        )
    }
}

/// The part of a [`scroll`] that needs the window: its position, its keys and its scrollbar.
fn scrolling(
    mut frame: Div,
    (area, children): (Stateful<Div>, Children),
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
    let area = Area {
        area,
        states: states.and_then(More::transition),
        children,
        axis: if horizontal {
            Axis::Horizontal
        } else {
            Axis::Vertical
        },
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
    let frame = Stated::of(frame, states);
    let frame = covered_if(filled, frame);
    if horizontal {
        raw(along(true, frame.0))
    } else {
        raw(Vertical(frame.0))
    }
}

/// The box in a [`scroll`] that moves, with the children in it. A `div` would lay them out one by
/// one, and not as [`Children::request_layout`] does.
struct Area {
    area: Stateful<Div>,
    /// How the space around and between the children moves, if it does.
    states: Option<More>,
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
        if let (Some(states), Some(id)) = (&self.states, id) {
            let looks = Looks::of_native(&area.base_style, states, id, false, window, cx);
            *area.base_style = looks.style(&area.base_style).clone();
        }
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
                    children.each(|child| {
                        child.prepaint(window, cx);
                    });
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
            |_, window, cx| children.each(|child| child.paint(window, cx)),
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
        let Some(own) = pixels(*padding) else {
            continue;
        };
        // Also where it is nothing: a padding that moves takes the margin along.
        *margin = Some((own - px(RING)).min(px(0.)).into());
        *padding = Some(own.max(px(RING)).into());
    }
    // Room for the scrollbar, so it does not cover the content.
    let side = if horizontal {
        &mut area.padding.bottom
    } else {
        &mut area.padding.right
    };
    if pixels(*side).is_some_and(|own| own < px(ROOM)) {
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

/// A length in pixels, where none is 0. Not known for a part of the parent.
fn pixels(length: Option<DefiniteLength>) -> Option<Pixels> {
    match length {
        Some(DefiniteLength::Absolute(length)) => Some(length.to_pixels(px(0.))),
        Some(DefiniteLength::Fraction(_)) => None,
        None => Some(px(0.)),
    }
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
