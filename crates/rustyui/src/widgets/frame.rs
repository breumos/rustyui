//! The box of a layout.

use super::{cover::covering, layout::side_by_side};
use crate::{
    Children,
    mount::{Placed, Spot, lay_out_at},
    style::StyleData,
};
use gpui::{
    App, Bounds, ContentMask, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, InteractiveElement, LayoutId, Pixels, Refineable, Style, StyleRefinement,
    Styled, Window, div,
};
use std::panic::Location;

/// A box with a look and children, as one element. A `div` would also carry what makes it react to
/// the pointer and the keyboard, and work out its look three times in a drawing.
pub(super) struct Frame {
    style: Box<StyleData>,
    /// Whether the children stand side by side.
    row: bool,
    children: Children,
    spot: Option<Spot>,
}

impl Frame {
    pub(super) fn new(mut style: Box<StyleData>, row: bool, children: Children) -> Self {
        style.settle();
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

/// What shows of what is in a box, if the box hides the rest.
#[inline]
fn clip(
    style: &StyleRefinement,
    bounds: Bounds<Pixels>,
    window: &Window,
) -> Option<ContentMask<Pixels>> {
    if style.overflow.x.is_none() && style.overflow.y.is_none() {
        return None;
    }
    resolved(style, None).overflow_mask(bounds, window.rem_size())
}

/// Runs `f`, the prepaint of what is in a box, cut off and as see-through as `style` asks. Also
/// gives where the pointer is over the box, if the box needs to know. Few do, so it is a pointer.
pub(super) fn prepaint_in<R>(
    style: &StyleData,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> (Option<Box<Hitbox>>, R) {
    let style = &style.base;
    window.with_content_mask(clip(style, bounds, window), |window| {
        // Before those of what is in the box, which are on top of it.
        let pointed = style
            .mouse_cursor
            .map(|_| Box::new(window.insert_hitbox(bounds, HitboxBehavior::Normal)));
        let Some(opacity) = style.opacity else {
            return (pointed, f(window, cx));
        };
        // Only a `div` can set the opacity of what is in it.
        let result = div().opacity(opacity).interactivity().prepaint(
            None,
            None,
            bounds,
            bounds.size,
            window,
            cx,
            |_, _, _, window, cx| f(window, cx),
        );
        (pointed, result)
    })
}

/// Paints a box with the look of `style`, and `f` in it. `pointed` is from [`prepaint_in`].
pub(super) fn paint_in(
    style: &StyleData,
    bounds: Bounds<Pixels>,
    pointed: Option<&Hitbox>,
    window: &mut Window,
    cx: &mut App,
    f: impl FnOnce(&mut Window, &mut App),
) {
    let style = &style.base;
    let f = |window: &mut Window, cx: &mut App| {
        if let (Some(cursor), Some(pointed)) = (style.mouse_cursor, pointed) {
            window.set_cursor_style(cursor, pointed);
        }
        window.with_content_mask(clip(style, bounds, window), |window| f(window, cx));
    };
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
    type PrepaintState = Option<Box<Hitbox>>;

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
                with_text(&self.style.base, window, |window| {
                    self.children.request_layout(window, cx);
                });
            });
        });
        let style = resolved(&self.style.base, self.spot);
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
    ) -> Option<Box<Hitbox>> {
        // A background shows the whole box.
        let shown = self.style.base.background.is_some().then_some(bounds);
        covering(shown, window, |window| {
            with_text(&self.style.base, window, |window| {
                let inside = |window: &mut Window, cx: &mut App| {
                    self.children.each(|child| {
                        child.prepaint(window, cx);
                    });
                };
                prepaint_in(&self.style, bounds, window, cx, inside).0
            })
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        pointed: &mut Option<Box<Hitbox>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let pointed = pointed.as_deref();
        paint_in(&self.style, bounds, pointed, window, cx, |window, cx| {
            with_text(&self.style.base, window, |window| {
                self.children.each(|child| child.paint(window, cx));
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::{prelude::*, testing};
    use gpui::Styled;

    static PRESSED: Atom<bool> = atom(|| false);

    fn cut_off() -> impl View {
        let press = || PRESSED.set(true);
        let mut short = column((text("Above").height(100), button("Below").on_press(press)));
        short.style_data().write().overflow_hidden();
        column(short.height(50))
    }

    /// Bug: a box draws its background and border but not the rest of its style, so what it cuts
    /// off still shows and can be pressed.
    #[test]
    fn what_a_box_cuts_off_cannot_be_pressed() {
        let mut app = testing::open(cut_off);
        app.click_at(10., 110.);
        assert!(!PRESSED.get());
    }
}
