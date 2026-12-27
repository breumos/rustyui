//! Where the widgets really are. The box that places a widget is often wider than what shows in
//! it, so each built-in widget marks its visible part with [`cover`]. An upper layer of a `stack`
//! keeps the pointer from what is under it only there, and a tooltip belongs only there.

use crate::{AnyView, raw};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, Pixels, Window,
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
        let before = AROUND.with_borrow(Clone::clone);
        let mut inside = before.clone();
        match &self.kind {
            Kind::Layer => inside.upper_layer = true,
            Kind::Measured(covered) => {
                covered.set(None);
                inside.measured = Some(covered.clone());
            }
            Kind::Cover => {
                // Before the child's own hitboxes, so it only blocks what is under it.
                covers(bounds, window);
                inside = Around::default();
            }
        }
        AROUND.set(inside);
        self.child.prepaint(window, cx);
        AROUND.set(before);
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
