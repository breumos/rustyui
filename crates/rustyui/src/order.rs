//! Which of the children of one parent is on top, and where Tab finds them.
//!
//! A parent draws its children in the order of their [`z_index`](crate::LayoutStyle::z_index), and
//! GPUI has Tab go through what is drawn in that order. So the parent, and everything around it,
//! then also tells GPUI where each child is written.

use crate::{
    AnyView,
    mount::{Placed, Spot, Steps, placed},
};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, Window,
};
use std::{cell::Cell, panic::Location};

thread_local! {
    /// The index of the element that was laid out last, until its parent takes it.
    static INDEX: Cell<Option<u16>> = const { Cell::new(None) };
    /// How many times children were drawn in another order than the written one.
    static CHANGES: Cell<u64> = const { Cell::new(0) };
}

/// Tells the parent of an element its index. Call it at the end of the layout of the element, after
/// what is in it.
pub(crate) fn set_index(index: u16) {
    INDEX.set(Some(index));
}

/// The index of the element that was just laid out: its own, or that of the element it only passes
/// on, such as what a widget returns.
pub(crate) fn take_index() -> u16 {
    INDEX.take().unwrap_or_default()
}

/// Records that children are drawn in another order than the written one.
pub(crate) fn change() {
    CHANGES.set(CHANGES.get() + 1);
}

/// Runs `f`, a prepaint, and says whether children in there are drawn in another order than the
/// written one. Then Tab needs [`written_at`] for everything beside them too.
pub(crate) fn changes<R>(f: impl FnOnce() -> R) -> (bool, R) {
    let before = CHANGES.get();
    let result = f();
    (CHANGES.get() != before, result)
}

/// Where the children of a parent start in the order of Tab. Dialogs come before.
const FIRST: isize = 1 << 16;

/// Runs `paint`, which paints what is written at `position` among its siblings.
pub(crate) fn written_at<R>(
    position: usize,
    window: &mut Window,
    paint: impl FnOnce(&mut Window) -> R,
) -> R {
    let place = isize::try_from(position).map_or(isize::MAX, |at| at.saturating_add(FIRST));
    window.with_tab_group(Some(place), paint)
}

/// Runs `paint`, which paints what is in a dialog with this many dialogs under it. Tab from the
/// dialog itself then goes to its first control, and not to one in the page or in another dialog.
pub(crate) fn in_dialog<R>(
    under: usize,
    window: &mut Window,
    paint: impl FnOnce(&mut Window) -> R,
) -> R {
    let place = isize::try_from(under).map_or(0, |under| FIRST - 1 - under);
    window.with_tab_group(Some(place), paint)
}

/// The view of a widget that is a GPUI element, with the index it was given.
#[inline]
pub(crate) fn at_index(view: AnyView, index: Option<u16>) -> AnyView {
    let Some(index) = index else {
        return view;
    };
    let AnyView(child, steps) = view;
    placed(Indexed {
        child,
        steps,
        index,
    })
}

/// Is laid out and drawn exactly as its child, and tells the parent the index, unless a look of the
/// child has one now.
struct Indexed {
    child: AnyElement,
    steps: &'static Steps,
    index: u16,
}

impl Placed for Indexed {
    fn place(&mut self, spot: Spot) {
        (self.steps.place)(&mut self.child, spot);
    }
}

impl Element for Indexed {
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
        let layout = self.child.request_layout(window, cx);
        if INDEX.get().is_none() {
            set_index(self.index);
        }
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
