//! The look of a box: its background, border, corners and shadow.

use super::{Style, write, write_some};
use crate::{Background, Color, Length};
use gpui::{Hsla, Pixels, Styled};

/// What the look of a box has besides the values of GPUI.
#[derive(Clone, Default)]
pub(crate) struct More {}

impl More {
    pub(super) fn add(&mut self, _later: Self) {}
}

/// The part of [`Style`] for what a box looks like.
pub trait BoxStyle: Style {
    /// A line around the box, inside its width and height.
    ///
    /// A box has one border colour: the last of the border methods sets it for every side.
    fn border(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        write_some(self, line(width, color), |it, (width, color)| {
            it.border(width).border_color(color)
        })
    }

    /// A line along the top. The colour is that of every side; see [`BoxStyle::border`].
    fn border_top(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        write_some(self, line(width, color), |it, (width, color)| {
            it.border_t(width).border_color(color)
        })
    }

    /// A line along the bottom. The colour is that of every side; see [`BoxStyle::border`].
    fn border_bottom(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        write_some(self, line(width, color), |it, (width, color)| {
            it.border_b(width).border_color(color)
        })
    }

    /// A line along the left. The colour is that of every side; see [`BoxStyle::border`].
    fn border_left(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        write_some(self, line(width, color), |it, (width, color)| {
            it.border_l(width).border_color(color)
        })
    }

    /// A line along the right. The colour is that of every side; see [`BoxStyle::border`].
    fn border_right(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        write_some(self, line(width, color), |it, (width, color)| {
            it.border_r(width).border_color(color)
        })
    }

    /// A shadow under the box, which takes no room.
    fn shadow(self, shadow: Shadow) -> Self {
        write(self, |it| match shadow {
            Shadow::Small => it.shadow_sm(),
            Shadow::Medium => it.shadow_md(),
            Shadow::Large => it.shadow_lg(),
        })
    }

    /// How solid the box and what is in it are, from 0 for unseen to 1.
    fn opacity(self, opacity: f32) -> Self {
        write(self, |it| it.opacity(opacity.clamp(0., 1.)))
    }

    /// Rounds the corners.
    fn radius(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded(radius))
    }

    /// What is behind the content of the box: a colour, or a
    /// [`linear_gradient`](crate::linear_gradient).
    fn background(self, background: impl Into<Background>) -> Self {
        let background = background.into();
        write(self, |it| it.bg(background.fill()))
    }
}

impl<S: Style> BoxStyle for S {}

fn line(width: impl Into<Length>, color: impl Into<Color>) -> Option<(Pixels, Hsla)> {
    Some((width.into().fixed()?, color.into().hsla()))
}

/// How far a box seems to stand above what is under it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shadow {
    /// Just above, for a card.
    Small,
    /// For what floats, such as a menu.
    Medium,
    /// For what covers the page.
    Large,
}
