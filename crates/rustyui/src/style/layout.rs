//! How big a box is, where it stands, and the room in it.

use super::{Style, write, write_some};
use crate::{Length, Number, widgets::layout::in_row};
use gpui::{DefiniteLength, GridPlacement, Refineable, StyleRefinement, Styled, relative};
use std::ops::Range;

/// What the layout of a box has besides the values of GPUI.
#[derive(Clone, Default)]
pub(crate) struct More {
    /// The layer of the box, from [`LayoutStyle::z_index`].
    pub(crate) z: Option<u16>,
}

impl More {
    pub(super) fn add(&mut self, later: Self) {
        self.z = later.z.or(self.z);
    }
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
        let width = width.into().any();
        write(self, |it| it.w(width))
    }

    /// Sets the height. A parent does not shrink it, unless it is a part of the parent, as in
    /// `.height(FULL)`.
    fn height(self, height: impl Into<Length>) -> Self {
        let height = height.into().any();
        write(self, |it| it.h(height))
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

    /// Shares the free space of the parent with the other growing children, one part each. See
    /// [`grow_by`](Self::grow_by) for more parts. A [`basis`](Self::basis) that was set, before or
    /// after, is the size it grows from; without one it grows from nothing.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// row((text("A").grow(), text("B").grow()));
    /// ```
    fn grow(self) -> Self {
        self.grow_by(1)
    }

    /// Shares the free space of the parent with the other growing children, `share` parts where
    /// `grow` takes one: `.grow_by(2)` is twice as wide as a sibling with `.grow()`. Like
    /// [`grow`](Self::grow), it keeps a [`basis`](Self::basis) that was set.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// row((text("A").grow(), text("B").grow_by(2)));
    /// ```
    fn grow_by(self, share: impl Number) -> Self {
        let share = share.number().max(0.);
        // The basis is filled in where all is known that was set: see `settle` and `lay_over`.
        write(self, |it| it.flex_grow(share).flex_shrink(1.))
    }

    /// How much of the missing room the box gives up when its parent has too little, as `shrink`
    /// parts. `.shrink(0)` keeps its size.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// row((text("A").shrink(0), text("B")));
    /// ```
    fn shrink(self, share: impl Number) -> Self {
        let share = share.number().max(0.);
        write(self, |it| it.flex_shrink(share))
    }

    /// The size along the layout before the free space is shared out, instead of the size of the
    /// content. With [`grow`](Self::grow), in either order, the box grows from this size.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// row((text("A").basis(200).grow(), text("B").basis(100).grow()));
    /// ```
    fn basis(self, size: impl Into<Length>) -> Self {
        let size = size.into().any();
        write(self, |it| it.flex_basis(size))
    }

    /// Where this box stands across its parent, in place of what the parent says for all children.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// row((text("A"), text("B").align_self(Align::End)));
    /// ```
    fn align_self(self, align: Align) -> Self {
        write(self, |it| match align {
            Align::Start => it.self_start(),
            Align::Center => it.self_center(),
            Align::End => it.self_end(),
            Align::Stretch => it.self_stretch(),
            Align::Baseline => it.self_baseline(),
        })
    }

    /// Takes the box out of the layout of its parent: it stands where `top`, `left` and the other
    /// sides say, against the parent box, and the other children do not leave room for it.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("Hi")).absolute().top(8).right(8);
    /// ```
    fn absolute(self) -> Self {
        write(self, |it| it.absolute())
    }

    /// The distance of an [`absolute`](Self::absolute) box from the top edge of its parent.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Hi").absolute().top(8);
    /// ```
    fn top(self, distance: impl Into<Length>) -> Self {
        let distance = distance.into().any();
        write(self, |mut it| {
            it.style().inset.top = Some(distance);
            it
        })
    }

    /// The distance of an [`absolute`](Self::absolute) box from the right edge of its parent.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Hi").absolute().right(8);
    /// ```
    fn right(self, distance: impl Into<Length>) -> Self {
        let distance = distance.into().any();
        write(self, |mut it| {
            it.style().inset.right = Some(distance);
            it
        })
    }

    /// The distance of an [`absolute`](Self::absolute) box from the bottom edge of its parent.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Hi").absolute().bottom(8);
    /// ```
    fn bottom(self, distance: impl Into<Length>) -> Self {
        let distance = distance.into().any();
        write(self, |mut it| {
            it.style().inset.bottom = Some(distance);
            it
        })
    }

    /// The distance of an [`absolute`](Self::absolute) box from the left edge of its parent.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Hi").absolute().left(8);
    /// ```
    fn left(self, distance: impl Into<Length>) -> Self {
        let distance = distance.into().any();
        write(self, |mut it| {
            it.style().inset.left = Some(distance);
            it
        })
    }

    /// The distance of an [`absolute`](Self::absolute) box from all four edges of its parent:
    /// `.inset(0)` fills the parent.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Hi").absolute().inset(0);
    /// ```
    fn inset(self, distance: impl Into<Length>) -> Self {
        let distance = distance.into().any();
        write(self, |mut it| {
            let inset = &mut it.style().inset;
            [inset.top, inset.right, inset.bottom, inset.left] = [Some(distance); 4];
            it
        })
    }

    /// Draws the box above the children of the same parent that have a lower index, also those that
    /// come later, and keeps the pointer from what is under it. Children with the same index are
    /// drawn as written, and one without an index is at 0. Tab goes through the controls as written,
    /// whatever their index. Dialogs, menus, tooltips and toasts stay above every index. Works on
    /// every widget, also in a look such as [`hover`](crate::StateStyle::hover). It does nothing on
    /// the root of a row of a [`list`](crate::list), which has no siblings.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("Hi")).absolute().top(0).z_index(1);
    /// ```
    fn z_index(mut self, index: u16) -> Self {
        self.style_data().more().layout.z = Some(index);
        self
    }

    /// Cuts off what is outside the box, on both sides.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("A long text")).height(10).overflow_hidden();
    /// ```
    fn overflow_hidden(self) -> Self {
        write(self, |it| it.overflow_hidden())
    }

    /// Cuts off what is outside the box on the left and the right.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("A long text")).width(10).overflow_x_hidden();
    /// ```
    fn overflow_x_hidden(self) -> Self {
        write(self, |it| it.overflow_x_hidden())
    }

    /// Cuts off what is above and below the box.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("A long text")).height(10).overflow_y_hidden();
    /// ```
    fn overflow_y_hidden(self) -> Self {
        write(self, |it| it.overflow_y_hidden())
    }

    /// Keeps the width over the height, as in `.aspect_ratio(16. / 9.)`, where one of the two is
    /// known.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("Hi")).width(160).aspect_ratio(16. / 9.);
    /// ```
    fn aspect_ratio(self, ratio: impl Number) -> Self {
        let ratio = ratio.number();
        write(self, |it| it.aspect_ratio(ratio))
    }

    /// In a [`grid`](crate::grid): spans this many columns.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// grid((text("A").column_span(2), text("B"))).columns(3);
    /// ```
    fn column_span(self, columns: u16) -> Self {
        write(self, |mut it| {
            // GPUI's own `col_span` also writes the start, and so drops a start line.
            let place = &mut it.style().grid_location_mut().column;
            if spans_all(place) {
                place.start = GridPlacement::Auto;
            }
            place.end = GridPlacement::Span(columns.max(1));
            it
        })
    }

    /// In a [`grid`](crate::grid): spans all columns.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// grid((text("A").column_span_full(), text("B"))).columns(3);
    /// ```
    fn column_span_full(self) -> Self {
        write(self, |it| it.col_span_full())
    }

    /// In a [`grid`](crate::grid): starts at this column, counting from 1. A negative number counts
    /// from the last column.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// grid(text("A").column_start(2)).columns(3);
    /// ```
    fn column_start(self, column: i16) -> Self {
        write(self, |it| it.col_start(column))
    }

    /// In a [`grid`](crate::grid): spans this many rows.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// grid((text("A").row_span(2), text("B"))).columns(2).rows(2);
    /// ```
    fn row_span(self, rows: u16) -> Self {
        write(self, |mut it| {
            it.style().grid_location_mut().row.end = GridPlacement::Span(rows.max(1));
            it
        })
    }

    /// In a [`grid`](crate::grid): starts at this row, counting from 1. A negative number counts
    /// from the last row.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// grid(text("A").row_start(2)).columns(2).rows(2);
    /// ```
    fn row_start(self, row: i16) -> Self {
        write(self, |it| it.row_start(row))
    }

    /// Centers the children across the direction of the layout: vertically in a row, horizontally
    /// in a column.
    fn center(self) -> Self {
        write(self, |it| it.items_center())
    }
}

impl<S: Style> LayoutStyle for S {}

/// Whether an item was told to span all columns or rows.
fn spans_all(place: &Range<GridPlacement>) -> bool {
    (place.start, place.end) == (GridPlacement::Line(1), GridPlacement::Line(-1))
}

/// Fills in what follows from the values that were set, when no more are to come.
pub(super) fn settle(style: &mut StyleRefinement) {
    if style.flex_grow.is_some() {
        style.flex_basis.get_or_insert(relative(0.).into());
    }
    if style.flex_shrink.is_none() && style.size.width.is_some() | style.size.height.is_some() {
        style.flex_shrink = shrink(style, None);
    }
}

/// How much a parent shrinks a box of which only the size was set, if that says it: not at all along
/// a side in pixels. Where one side is in pixels and the other a part of the parent, it depends on
/// whether the box stands in a row, which is only known when it is laid out.
fn shrink(style: &StyleRefinement, row: Option<bool>) -> Option<f32> {
    let part = |side: Option<gpui::Length>| match side {
        Some(gpui::Length::Definite(DefiniteLength::Absolute(_))) => Some(false),
        Some(gpui::Length::Definite(DefiniteLength::Fraction(_))) => Some(true),
        _ => None,
    };
    let holds = match (part(style.size.width), part(style.size.height), row) {
        (Some(width), Some(height), Some(row)) => !(if row { width } else { height }),
        (Some(width), Some(height), None) => !width && !height,
        (Some(part), None, _) | (None, Some(part), _) => !part,
        (None, None, _) => false,
    };
    holds.then_some(0.)
}

/// How much a parent shrinks a box where [`settle`] could not say it. Call it while the box is laid
/// out, before what is in it.
#[inline]
pub(crate) fn held(style: &StyleRefinement) -> Option<f32> {
    undecided(style)
        .then(|| shrink(style, Some(in_row())))
        .flatten()
}

/// Whether [`held`] has something to say about a box.
#[inline]
pub(crate) fn undecided(style: &StyleRefinement) -> bool {
    style.flex_shrink.is_none() && style.size.width.is_some() && style.size.height.is_some()
}

/// Puts `later` over `style`. For each end of a place in a grid that `later` leaves open, what was
/// said before stays: a look with `row_start` does not take away a column span.
pub(super) fn refine(style: &mut StyleRefinement, later: &StyleRefinement) {
    let earlier = style.grid_location.clone();
    style.refine(later);
    let (Some(earlier), Some(now)) = (earlier, style.grid_location.as_mut()) else {
        return;
    };
    for (now, earlier) in [
        (&mut now.column, earlier.column),
        (&mut now.row, earlier.row),
    ] {
        let taken_back = spans_all(&earlier) && now.end != GridPlacement::Auto;
        if now.start == GridPlacement::Auto && !taken_back {
            now.start = earlier.start;
        }
        if now.end == GridPlacement::Auto {
            now.end = earlier.end;
        }
    }
}

/// Puts the look `later` over the settled `style` of a widget, while it is laid out.
pub(super) fn lay_over(style: &mut StyleRefinement, later: &StyleRefinement) {
    refine(style, later);
    if later.flex_grow.is_some() {
        style.flex_basis.get_or_insert(relative(0.).into());
    }
    if style.flex_shrink.is_none() && later.size.width.is_some() | later.size.height.is_some() {
        style.flex_shrink = shrink(style, Some(in_row()));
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
    /// On the line of the first line of text of each child, so texts of different sizes read as
    /// one line. Only in a [`row`](crate::row); in a column it is the same as `Start`.
    Baseline,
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
    /// Each child with the same free space on both sides, so the space at the ends is half of the
    /// space between the children.
    Around,
    /// The same free space between the children and at both ends.
    Evenly,
}
