//! Styling methods and the values they take.

use gpui::{Div, FontWeight, Hsla, Pixels, StyleRefinement, Styled, TextAlign, div, px};
use std::cell::Cell;

/// Style data that GPUI's style methods write to where it is, instead of moving it at every call.
#[doc(hidden)]
pub struct InPlace<'a>(pub(crate) &'a mut StyleRefinement);

impl Styled for InPlace<'_> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0
    }
}

/// Styling for layout, text and image widgets. Numbers are pixels and colours are `0xRRGGBB`.
///
/// Where two methods set the same thing, the later call wins: `.padding(16).padding_left(4)` leaves
/// 4 on the left, and `.padding_left(4).padding(16)` leaves 16. There is no margin; `gap` does that.
///
/// A look used in several places is a plain function:
///
/// ```
/// use rustyui::prelude::*;
///
/// fn card<S: Style>(it: S) -> S {
///     it.padding(16).radius(8).border(1, 0xe4e4e7).shadow(Shadow::Small)
/// }
///
/// card(column(text("Hi")));
/// ```
pub trait Style: Sized {
    /// Writes to the style data of the widget. Every method below goes through it.
    ///
    /// A widget implements this one, or [`map_frame`](Self::map_frame) if it keeps a `Div`.
    #[doc(hidden)]
    fn restyle(self, f: impl FnOnce(InPlace<'_>) -> InPlace<'_>) -> Self {
        self.map_frame(|mut frame| {
            f(InPlace(frame.style()));
            frame
        })
    }

    #[doc(hidden)]
    fn map_frame(self, f: impl FnOnce(Div) -> Div) -> Self {
        self.restyle(|it| {
            let mut frame = div();
            std::mem::swap(frame.style(), it.0);
            *it.0 = std::mem::take(f(frame).style());
            it
        })
    }

    /// The space between children.
    fn gap(self, gap: impl Into<Length>) -> Self {
        let gap = gap.into().pixels();
        self.restyle(|it| it.gap(gap))
    }

    /// The space between the edge and the content, on all sides.
    fn padding(self, padding: impl Into<Length>) -> Self {
        let padding = padding.into().pixels();
        self.restyle(|it| it.p(padding))
    }

    /// The space between the edge and the content, left and right.
    fn padding_x(self, padding: impl Into<Length>) -> Self {
        let padding = padding.into().pixels();
        self.restyle(|it| it.px(padding))
    }

    /// The space between the edge and the content, above and below.
    fn padding_y(self, padding: impl Into<Length>) -> Self {
        let padding = padding.into().pixels();
        self.restyle(|it| it.py(padding))
    }

    /// The space between the top edge and the content.
    fn padding_top(self, padding: impl Into<Length>) -> Self {
        let padding = padding.into().pixels();
        self.restyle(|it| it.pt(padding))
    }

    /// The space between the bottom edge and the content.
    fn padding_bottom(self, padding: impl Into<Length>) -> Self {
        let padding = padding.into().pixels();
        self.restyle(|it| it.pb(padding))
    }

    /// The space between the left edge and the content.
    fn padding_left(self, padding: impl Into<Length>) -> Self {
        let padding = padding.into().pixels();
        self.restyle(|it| it.pl(padding))
    }

    /// The space between the right edge and the content.
    fn padding_right(self, padding: impl Into<Length>) -> Self {
        let padding = padding.into().pixels();
        self.restyle(|it| it.pr(padding))
    }

    /// Sets the width, which a parent then does not shrink.
    fn width(self, width: impl Into<Length>) -> Self {
        let width = width.into().pixels();
        self.restyle(|it| it.w(width).flex_shrink_0())
    }

    /// Sets the height, which a parent then does not shrink.
    fn height(self, height: impl Into<Length>) -> Self {
        let height = height.into().pixels();
        self.restyle(|it| it.h(height).flex_shrink_0())
    }

    /// The box is never narrower than this, also where its parent has less room.
    fn min_width(self, width: impl Into<Length>) -> Self {
        let width = width.into().pixels();
        self.restyle(|it| it.min_w(width))
    }

    /// The box is never wider than this, also where its parent has more room.
    fn max_width(self, width: impl Into<Length>) -> Self {
        let width = width.into().pixels();
        self.restyle(|it| it.max_w(width))
    }

    /// The box is never shorter than this, also where its parent has less room.
    fn min_height(self, height: impl Into<Length>) -> Self {
        let height = height.into().pixels();
        self.restyle(|it| it.min_h(height))
    }

    /// The most height the box can have. What does not fit still shows; use
    /// [`scroll`](crate::scroll) to scroll it.
    fn max_height(self, height: impl Into<Length>) -> Self {
        let height = height.into().pixels();
        self.restyle(|it| it.max_h(height))
    }

    /// A line around the box, inside its width and height.
    ///
    /// A box has one border colour: the last of the border methods sets it for every side.
    fn border(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        let (width, color) = (width.into().pixels(), color.into());
        self.restyle(|it| it.border(width).border_color(color.hsla()))
    }

    /// A line along the top. The colour is that of every side; see [`Style::border`].
    fn border_top(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        let (width, color) = (width.into().pixels(), color.into());
        self.restyle(|it| it.border_t(width).border_color(color.hsla()))
    }

    /// A line along the bottom. The colour is that of every side; see [`Style::border`].
    fn border_bottom(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        let (width, color) = (width.into().pixels(), color.into());
        self.restyle(|it| it.border_b(width).border_color(color.hsla()))
    }

    /// A line along the left. The colour is that of every side; see [`Style::border`].
    fn border_left(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        let (width, color) = (width.into().pixels(), color.into());
        self.restyle(|it| it.border_l(width).border_color(color.hsla()))
    }

    /// A line along the right. The colour is that of every side; see [`Style::border`].
    fn border_right(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        let (width, color) = (width.into().pixels(), color.into());
        self.restyle(|it| it.border_r(width).border_color(color.hsla()))
    }

    /// A shadow under the box, which takes no room.
    fn shadow(self, shadow: Shadow) -> Self {
        self.restyle(|it| shadowed(it, shadow))
    }

    /// How solid the box and what is in it are, from 0 for unseen to 1.
    fn opacity(self, opacity: f32) -> Self {
        self.restyle(|it| it.opacity(opacity.clamp(0., 1.)))
    }

    /// Rounds the corners.
    fn radius(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().pixels();
        self.restyle(|it| it.rounded(radius))
    }

    /// Takes the free space of the parent, and no more than that.
    fn grow(self) -> Self {
        self.restyle(|it| {
            let mut it = it.flex_1();
            // A least size that was asked for stays.
            let least = &mut it.style().min_size;
            least.width.get_or_insert(px(0.).into());
            least.height.get_or_insert(px(0.).into());
            it
        })
    }

    /// Centers the children across the direction of the layout: vertically in a row, horizontally
    /// in a column.
    fn center(self) -> Self {
        self.restyle(|it| it.items_center())
    }

    /// The colour behind the box.
    fn background(self, color: impl Into<Color>) -> Self {
        let color = color.into();
        self.restyle(|it| it.bg(color.hsla()))
    }

    /// The colour of the text inside.
    fn color(self, color: impl Into<Color>) -> Self {
        let color = color.into();
        self.restyle(|it| it.text_color(color.hsla()))
    }

    /// The size of the text inside.
    fn size(self, size: impl Into<Length>) -> Self {
        let size = size.into().pixels();
        self.restyle(|it| it.text_size(size))
    }

    /// Makes the text inside bold.
    fn bold(self) -> Self {
        self.restyle(|it| it.font_weight(FontWeight::BOLD))
    }

    /// How heavy the text inside is, kept between 100 and 900: 400 is usual and 700 is bold. A font
    /// without that weight uses the nearest one it has.
    fn weight(self, weight: u16) -> Self {
        self.restyle(|it| it.font_weight(FontWeight(weight.clamp(100, 900).into())))
    }

    /// Slants the text inside.
    fn italic(self) -> Self {
        self.restyle(|it| it.italic())
    }

    /// Draws a line under the text inside.
    fn underline(self) -> Self {
        self.restyle(|it| it.underline())
    }

    /// Draws a line through the text inside.
    fn strikethrough(self) -> Self {
        self.restyle(|it| it.line_through())
    }

    /// Where the lines of the text inside stand in their box. [`Align::Stretch`] is the same as
    /// [`Align::Start`]: there is no justified text.
    fn text_align(self, align: Align) -> Self {
        let align = match align {
            Align::Start | Align::Stretch => TextAlign::Left,
            Align::Center => TextAlign::Center,
            Align::End => TextAlign::Right,
        };
        self.restyle(|it| it.text_align(align))
    }

    /// The font family of the text inside, such as `"Menlo"`. A family that is not installed is
    /// replaced by another font.
    fn font(self, family: impl Into<String>) -> Self {
        let family: String = family.into();
        self.restyle(|it| it.font_family(family))
    }

    /// Applies `style` only when `condition` holds:
    /// `.style_if(done, |it| it.strikethrough())`.
    fn style_if(self, condition: bool, style: impl FnOnce(Self) -> Self) -> Self {
        if condition { style(self) } else { self }
    }
}

pub(crate) fn shadowed<S: Styled>(it: S, shadow: Shadow) -> S {
    match shadow {
        Shadow::Small => it.shadow_sm(),
        Shadow::Medium => it.shadow_md(),
        Shadow::Large => it.shadow_lg(),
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

/// A number of pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Length(f32);

impl Length {
    pub(crate) fn pixels(self) -> Pixels {
        px(self.0)
    }
}

impl From<i32> for Length {
    fn from(pixels: i32) -> Self {
        Self(pixels as f32)
    }
}

impl From<f32> for Length {
    fn from(pixels: f32) -> Self {
        Self(pixels)
    }
}

impl From<f64> for Length {
    fn from(pixels: f64) -> Self {
        Self(pixels as f32)
    }
}

/// A colour, written `0xRRGGBB`. Every colour method takes the number itself or a `Color`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color(u32);

impl Color {
    /// A colour from `0xRRGGBB`, usable in a `const`.
    #[must_use]
    pub const fn new(rgb: u32) -> Self {
        Self(rgb & 0xff_ffff)
    }

    pub(crate) fn hsla(self) -> Hsla {
        gpui::rgb(self.0).into()
    }

    /// The contrast of two colours, from 1 to 21, as defined by WCAG 2.
    pub(crate) fn contrast(self, other: Self) -> f32 {
        thread_local! {
            /// The last pair, as a screen asks for the same one again and again.
            static LAST: Cell<(Color, Color, f32)> = const { Cell::new((Color(0), Color(0), 1.)) };
        }
        let (first, second, ratio) = LAST.get();
        if (first, second) == (self, other) {
            return ratio;
        }
        let (a, b) = (self.luminance() + 0.05, other.luminance() + 0.05);
        let ratio = a.max(b) / a.min(b);
        LAST.set((self, other, ratio));
        ratio
    }

    /// How bright the colour looks, from 0 for black to 1 for white, as defined by WCAG 2.
    pub(crate) fn luminance(self) -> f32 {
        let gpui::Rgba { r, g, b, .. } = gpui::rgb(self.0);
        let linear = |channel: f32| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }
}

impl From<u32> for Color {
    fn from(rgb: u32) -> Self {
        Self::new(rgb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Frame(Div);

    impl Style for Frame {
        fn map_frame(self, f: impl FnOnce(Div) -> Div) -> Self {
            Self(f(self.0))
        }
    }

    #[test]
    fn a_weight_is_kept_between_100_and_900() {
        let weight = |weight| Frame(gpui::div()).weight(weight).0.style().text.font_weight;
        assert_eq!(weight(0), Some(FontWeight(100.)));
        assert_eq!(weight(u16::MAX), Some(FontWeight(900.)));
    }
}
