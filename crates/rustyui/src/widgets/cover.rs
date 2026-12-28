//! Where the widgets really are. The box that places a widget is often wider than what shows in
//! it, so each built-in widget marks its visible part with [`cover`]. An upper layer of a `stack`
//! keeps the pointer from what is under it only there, and a tooltip belongs only there.

use super::frame::resolved;
use crate::{
    AnyView,
    mount::{Placed, Spot},
    view::raw_in,
};
use gpui::{
    AnyElement, App, Bounds, Display, Element, ElementId, GlobalElementId, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, Pixels, StyleRefinement, Styled, Window,
};
use std::{
    cell::{Cell, RefCell},
    panic::Location,
    rc::Rc,
};

/// The bounds of everything that shows inside a [`measured`] element. `None` for nothing.
pub(super) type Covered = Rc<Cell<Option<Bounds<Pixels>>>>;

/// What the elements being prepainted are inside of, up to the nearest [`cover`].
#[derive(Clone, Default)]
struct Around {
    upper_layer: bool,
    measured: Option<Covered>,
}

thread_local! {
    static AROUND: RefCell<Around> = RefCell::default();
}

/// Marks an upper layer of a `stack`.
pub(super) fn layer(child: impl IntoElement) -> Region {
    Region::new(child, Kind::Layer)
}

/// Marks a part of the screen that shows something.
pub(super) fn cover(child: impl IntoElement) -> Region {
    Region::new(child, Kind::Cover)
}

/// The finished view of a box. With a background it shows as a whole, and covers what is under it.
pub(super) fn covered_if(filled: bool, element: impl IntoElement) -> AnyView {
    covered_in(filled, true, element)
}

/// Like [`covered_if`]. A box that is not `in_flow` (it is `absolute`) takes no room in a scroll.
pub(super) fn covered_in(filled: bool, in_flow: bool, element: impl IntoElement) -> AnyView {
    if filled {
        raw_in(cover(element), in_flow)
    } else {
        raw_in(element, in_flow)
    }
}

/// Tells the covers around `bounds` that something shows there. It is what [`cover`] does, for an
/// element that draws itself. Call it in prepaint.
pub(super) fn covers(bounds: Bounds<Pixels>, window: &mut Window) {
    AROUND.with_borrow(|around| {
        if around.upper_layer {
            window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll);
        }
        if let Some(covered) = &around.measured {
            covered.set(Some(
                covered.get().map_or(bounds, |seen| seen.union(&bounds)),
            ));
        }
    });
}

/// Runs `f`, the prepaint of what is in an element, inside a cover over `bounds` if there are any.
pub(super) fn covering<R>(
    bounds: Option<Bounds<Pixels>>,
    window: &mut Window,
    f: impl FnOnce(&mut Window) -> R,
) -> R {
    let Some(bounds) = bounds else {
        return f(window);
    };
    // Before the hitboxes of what is in it, so it only blocks what is under it.
    covers(bounds, window);
    let before = AROUND.take();
    let result = f(window);
    AROUND.set(before);
    result
}

/// Runs `f`, the prepaint of an element that is above its siblings: what it shows keeps the pointer
/// from them.
pub(crate) fn in_upper_layer<R>(f: impl FnOnce() -> R) -> R {
    let before = AROUND.with_borrow_mut(|around| std::mem::replace(&mut around.upper_layer, true));
    let result = f();
    AROUND.with_borrow_mut(|around| around.upper_layer = before);
    result
}

/// Writes to `covered` where the covers inside are, each time the screen is drawn.
pub(super) fn measured(child: impl IntoElement, covered: Covered) -> Region {
    Region::new(child, Kind::Measured(covered))
}

enum Kind {
    Layer,
    Cover,
    Measured(Covered),
}

/// An element that is laid out and drawn exactly as its child.
pub(super) struct Region {
    child: AnyElement,
    kind: Kind,
}

impl Region {
    fn new(child: impl IntoElement, kind: Kind) -> Self {
        Self {
            child: child.into_any_element(),
            kind,
        }
    }
}

impl Element for Region {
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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        match &self.kind {
            Kind::Layer => in_upper_layer(|| {
                child.prepaint(window, cx);
            }),
            Kind::Measured(covered) => {
                covered.set(None);
                let covered = Some(covered.clone());
                let before = AROUND
                    .with_borrow_mut(|around| std::mem::replace(&mut around.measured, covered));
                child.prepaint(window, cx);
                AROUND.with_borrow_mut(|around| around.measured = before);
            }
            Kind::Cover => covering(Some(bounds), window, |window| {
                child.prepaint(window, cx);
            }),
        }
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

/// A box of its own around one control, that is also the [`cover`] of it: one layout node and one
/// element where a `div` with a `Region` in it would be two. The control keeps its own size in a
/// column, and stands at the bottom in a row.
pub(super) struct Shrink {
    child: AnyView,
    style: StyleRefinement,
    spot: Option<Spot>,
}

impl Shrink {
    pub(super) fn new(child: AnyView) -> Self {
        Self {
            child,
            style: StyleRefinement::default(),
            spot: None,
        }
        .flex()
        .min_w_0()
        .items_end()
    }
}

impl Styled for Shrink {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Placed for Shrink {
    fn place(&mut self, spot: Spot) {
        self.spot = Some(spot);
        // This box is the item, and the control is alone in it.
        self.child.place(Spot { item: None, ..spot });
    }
}

impl Element for Shrink {
    type RequestLayoutState = LayoutId;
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
    ) -> (LayoutId, LayoutId) {
        let child = self.child.element().request_layout(window, cx);
        let style = resolved(&self.style, self.spot);
        debug_assert_eq!(style.display, Display::Flex);
        (window.request_layout(style, [child], cx), child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        child: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        // The cover is the control, not the box that stretches around it.
        let bounds = window.layout_bounds(*child);
        covering(Some(bounds), window, |window| {
            self.child.element().prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.element().paint(window, cx);
    }
}
