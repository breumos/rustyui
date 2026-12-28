//! Where the widgets really are. The box that places a widget is often wider than what shows in
//! it, so each built-in widget marks its visible part with [`cover`]. An upper layer of a `stack`
//! keeps the pointer from what is under it only there, and a tooltip belongs only there.

use super::frame::resolved;
use crate::{
    AnyView,
    mount::{Placed, Spot},
    raw,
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
    if filled {
        raw(cover(element))
    } else {
        raw(element)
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

/// Starts a cover over `bounds`. Gives what was around, to put back after the child.
fn enter_cover(bounds: Bounds<Pixels>, window: &mut Window) -> Around {
    // Before the child's own hitboxes, so it only blocks what is under it.
    covers(bounds, window);
    AROUND.take()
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
    let before = enter_cover(bounds, window);
    let result = f(window);
    AROUND.set(before);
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
        // What was around, put back after the child.
        let before = match &self.kind {
            Kind::Layer => AROUND.with_borrow_mut(|around| {
                let before = Around {
                    upper_layer: around.upper_layer,
                    measured: None,
                };
                around.upper_layer = true;
                before
            }),
            Kind::Measured(covered) => {
                covered.set(None);
                AROUND.with_borrow_mut(|around| Around {
                    upper_layer: false,
                    measured: around.measured.replace(covered.clone()),
                })
            }
            Kind::Cover => enter_cover(bounds, window),
        };
        self.child.prepaint(window, cx);
        AROUND.with_borrow_mut(|around| match &self.kind {
            Kind::Layer => around.upper_layer = before.upper_layer,
            Kind::Measured(_) => around.measured = before.measured,
            Kind::Cover => *around = before,
        });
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
pub(super) struct Fit {
    child: AnyView,
    style: StyleRefinement,
    spot: Option<Spot>,
}

impl Fit {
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

impl Styled for Fit {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Placed for Fit {
    fn place(&mut self, spot: Spot) {
        self.spot = Some(spot);
        // This box is the item, and the control is alone in it.
        self.child.place(Spot { item: None, ..spot });
    }
}

impl Element for Fit {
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
