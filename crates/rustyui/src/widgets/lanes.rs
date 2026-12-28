//! What a box knows about where it stands while it is laid out: in a row, in a scroll that goes
//! up and down.

use crate::order::in_dialog;
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Styled, Window,
};
use std::cell::Cell;

thread_local! {
    /// Whether what is being laid out is in a scroll that goes up and down.
    static IN_VERTICAL: Cell<bool> = const { Cell::new(false) };
    /// Whether what is being laid out stands side by side with its siblings.
    static IN_ROW: Cell<bool> = const { Cell::new(false) };
}

/// Whether what is being laid out stands side by side with its siblings.
pub(crate) fn in_row() -> bool {
    IN_ROW.get()
}

/// Whether what is being laid out is in a scroll that goes up and down.
pub(super) fn in_vertical() -> bool {
    IN_VERTICAL.get()
}

/// Runs `f`, which lays out the children of a box, as standing in a row or not.
pub(super) fn side_by_side<R>(row: bool, f: impl FnOnce() -> R) -> R {
    let outer = IN_ROW.replace(row);
    let result = f();
    IN_ROW.set(outer);
    result
}

/// Marks what is in something that scrolls up and down, while it is laid out.
pub(super) struct Vertical {
    child: AnyElement,
    /// The dialog that this is the content of.
    dialog: Option<usize>,
}

impl Vertical {
    pub(super) fn new(child: impl IntoElement) -> Self {
        Self {
            child: child.into_any_element(),
            dialog: None,
        }
    }

    /// The content of a dialog with this many dialogs under it.
    pub(super) fn of_dialog(child: impl IntoElement, under: usize) -> Self {
        Self {
            dialog: Some(under),
            ..Self::new(child)
        }
    }
}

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
        let layout = self.child.request_layout(window, cx);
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
        match self.dialog {
            Some(under) => in_dialog(under, window, |window| self.child.paint(window, cx)),
            None => self.child.paint(window, cx),
        }
    }
}

/// Remembers whether it stands in a scroll that goes up and down, and says so again when its child
/// is made and laid out in `prepaint`, as a [`container`](super::container::container) does.
pub(super) struct Remembered {
    child: AnyElement,
}

/// Wraps `child`, which is laid out in `prepaint`, so that it knows what it stands in.
pub(super) fn remembered(child: impl IntoElement) -> Remembered {
    Remembered {
        child: child.into_any_element(),
    }
}

impl Element for Remembered {
    type RequestLayoutState = bool;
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
    ) -> (LayoutId, bool) {
        let vertical = IN_VERTICAL.get();
        (self.child.request_layout(window, cx), vertical)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        vertical: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let outer = IN_VERTICAL.replace(*vertical);
        self.child.prepaint(window, cx);
        IN_VERTICAL.set(outer);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut bool,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// Lays out `child` as standing in a row, or not.
pub(super) fn along(row: bool, child: impl IntoElement + 'static) -> Along {
    along_at(move |_| (row, child.into_any_element()))
}

/// Makes a child while it is laid out. `make` is told whether it stands in a row, and says whether
/// its child does.
pub(super) fn along_at(make: impl FnOnce(bool) -> (bool, AnyElement) + 'static) -> Along {
    Along(Some(Box::new(make)))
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
