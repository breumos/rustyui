//! How big a box is, where it stands, and the room in it.

use super::{Style, write, write_some};
use crate::Length;
use gpui::Styled;

/// What the layout of a box has besides the values of GPUI.
#[derive(Clone, Default)]
pub(crate) struct More {}

impl More {
    pub(super) fn add(&mut self, _later: Self) {}
}

/// The part of [`Style`] for sizes and room.
pub trait LayoutStyle: Style {
    /// The space between children.
    fn gap(self, gap: impl Into<Length>) -> Self {
        write_some(self, gap.into().definite(), |it, gap| it.gap(gap))
    }

    /// The space between the edge and the content, on all sides.
    fn padding(self, padding: impl Into<Length>) -> Self {
        write_some(self, padding.into().definite(), |it, padding| it.p(padding))
    }

    /// The space between the edge and the content, left and right.
    fn padding_x(self, padding: impl Into<Length>) -> Self {
        write_some(self, padding.into().definite(), |it, padding| {
            it.px(padding)
        })
    }

    /// The space between the edge and the content, above and below.
    fn padding_y(self, padding: impl Into<Length>) -> Self {
        write_some(self, padding.into().definite(), |it, padding| {
            it.py(padding)
        })
    }

    /// The space between the top edge and the content.
    fn padding_top(self, padding: impl Into<Length>) -> Self {
        write_some(self, padding.into().definite(), |it, padding| {
            it.pt(padding)
        })
    }

    /// The space between the bottom edge and the content.
    fn padding_bottom(self, padding: impl Into<Length>) -> Self {
        write_some(self, padding.into().definite(), |it, padding| {
            it.pb(padding)
        })
    }

    /// The space between the left edge and the content.
    fn padding_left(self, padding: impl Into<Length>) -> Self {
        write_some(self, padding.into().definite(), |it, padding| {
            it.pl(padding)
        })
    }

    /// The space between the right edge and the content.
    fn padding_right(self, padding: impl Into<Length>) -> Self {
        write_some(self, padding.into().definite(), |it, padding| {
            it.pr(padding)
        })
    }

    /// Sets the width. A parent does not shrink it, unless it is a part of the parent, as in
    /// `.width(percent(50))`.
    fn width(self, width: impl Into<Length>) -> Self {
        let width = width.into();
        write(self, |it| held(it.w(width.any()), width))
    }

    /// Sets the height. A parent does not shrink it, unless it is a part of the parent, as in
    /// `.height(FULL)`.
    fn height(self, height: impl Into<Length>) -> Self {
        let height = height.into();
        write(self, |it| held(it.h(height.any()), height))
    }

    /// The box is never narrower than this, also where its parent has less room.
    fn min_width(self, width: impl Into<Length>) -> Self {
        let width = width.into().any();
        write(self, |it| it.min_w(width))
    }

    /// The box is never wider than this, also where its parent has more room.
    fn max_width(self, width: impl Into<Length>) -> Self {
        let width = width.into().any();
        write(self, |it| it.max_w(width))
    }

    /// The box is never shorter than this, also where its parent has less room.
    fn min_height(self, height: impl Into<Length>) -> Self {
        let height = height.into().any();
        write(self, |it| it.min_h(height))
    }

    /// The most height the box can have. What does not fit still shows; use
    /// [`scroll`](crate::scroll) to scroll it.
    fn max_height(self, height: impl Into<Length>) -> Self {
        let height = height.into().any();
        write(self, |it| it.max_h(height))
    }

    /// Takes the free space of the parent, and no more than that.
    fn grow(self) -> Self {
        write(self, |it| it.flex_1())
    }

    /// Centers the children across the direction of the layout: vertically in a row, horizontally
    /// in a column.
    fn center(self) -> Self {
        write(self, |it| it.items_center())
    }
}

impl<S: Style> LayoutStyle for S {}

/// Keeps a parent from shrinking a side that was set to pixels.
fn held<S: Styled>(it: S, side: Length) -> S {
    if side.fixed().is_some() {
        it.flex_shrink_0()
    } else {
        it
    }
}

/// Where children stand across a layout, or lines of text in their box.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    /// At the left of a column or the top of a row.
    Start,
    /// In the middle.
    Center,
    /// At the right of a column or the bottom of a row.
    End,
    /// From one side to the other, which is what a layout does without being told.
    Stretch,
}

/// Where the children of a layout stand along it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Justify {
    /// Together at the top of a column or the left of a row.
    Start,
    /// Together in the middle.
    Center,
    /// Together at the bottom of a column or the right of a row.
    End,
    /// The first and last at the ends, with the free space shared between the children.
    Between,
}
