//! The box of a layout.

use super::{cover::covering, layout::side_by_side};
use crate::{
    Children,
    mount::{Placed, Spot, lay_out_at},
};
use gpui::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, InteractiveElement,
    LayoutId, Pixels, Refineable, Style, StyleRefinement, Styled, Window, div,
};
use std::panic::Location;

/// A box with a look and children, as one element. A `div` would also carry what makes it react to
/// the pointer and the keyboard, and work out its look three times in a drawing.
pub(super) struct Frame {
    style: Box<StyleRefinement>,
    /// Whether the children stand side by side.
    row: bool,
    children: Children,
    spot: Option<Spot>,
}

impl Frame {
    pub(super) fn new(style: Box<StyleRefinement>, row: bool, children: Children) -> Self {
        Self {
            style,
            row,
            children,
            spot: None,
        }
    }
}

/// Runs `f` with the text style that what is in a box takes over.
fn with_text<R>(
    style: &StyleRefinement,
    window: &mut Window,
    f: impl FnOnce(&mut Window) -> R,
) -> R {
    if style.text.is_some() {
        window.with_text_style(Some(style.text.clone()), f)
    } else {
        f(window)
    }
}

/// The whole style of a box, that keeps its size when it is the item of a scroll.
pub(super) fn resolved(style: &StyleRefinement, spot: Option<Spot>) -> Style {
    let mut resolved = Style::default();
    resolved.refine(style);
    if spot.is_some_and(|spot| spot.item.is_some()) {
        (resolved.flex_grow, resolved.flex_shrink) = (0., 0.);
        resolved.flex_basis = gpui::Length::Auto;
    }
    resolved
}

/// Runs `f`, the prepaint of what is in a box, as see-through as `style` asks.
pub(super) fn prepaint_in<R>(
    style: &StyleRefinement,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    let Some(opacity) = style.opacity else {
        return f(window, cx);
    };
    // Only a `div` can set the opacity of what is in it.
    div().opacity(opacity).interactivity().prepaint(
        None,
        None,
        bounds,
        bounds.size,
        window,
        cx,
        |_, _, _, window, cx| f(window, cx),
    )
}

/// Paints a box with the look of `style`, and `f` in it.
pub(super) fn paint_in(
    style: &StyleRefinement,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
    f: impl FnOnce(&mut Window, &mut App),
) {
    let shows =
        style.background.is_some() || style.border_color.is_some() || style.box_shadow.is_some();
    let paint = |window: &mut Window, cx: &mut App| {
        if shows {
            resolved(style, None).paint(bounds, window, cx, f);
        } else {
            f(window, cx);
        }
    };
    let Some(opacity) = style.opacity else {
        return paint(window, cx);
    };
    div().opacity(opacity).interactivity().paint(
        None,
        None,
        bounds,
        None,
        window,
        cx,
        |_, window, cx| paint(window, cx),
    );
}

impl Placed for Frame {
    fn place(&mut self, spot: Spot) {
        self.spot = Some(spot);
    }
}

impl Element for Frame {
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
        side_by_side(self.row, || {
            lay_out_at(self.spot, window, |window| {
                with_text(&self.style, window, |window| {
                    self.children.request_layout(window, cx);
                });
            });
        });
        let style = resolved(&self.style, self.spot);
        (
            window.request_layout(style, self.children.layouts(), cx),
            (),
        )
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
        // A background shows the whole box.
        let shown = self.style.background.is_some().then_some(bounds);
        covering(shown, window, |window| {
            with_text(&self.style, window, |window| {
                prepaint_in(&self.style, bounds, window, cx, |window, cx| {
                    self.children.each(|child| {
                        child.prepaint(window, cx);
                    });
                });
            });
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        paint_in(&self.style, bounds, window, cx, |window, cx| {
            with_text(&self.style, window, |window| {
                self.children.each(|child| child.paint(window, cx));
            });
        });
    }
}
