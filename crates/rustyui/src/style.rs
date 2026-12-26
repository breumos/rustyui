//! Styling methods and the values they take.

use gpui::{Div, FontWeight, Hsla, Pixels, Styled, px};

/// Styling for layout, text and image widgets. Numbers are pixels and colours are `0xRRGGBB`.
pub trait Style: Sized {
    #[doc(hidden)]
    fn map_frame(self, f: impl FnOnce(Div) -> Div) -> Self;

    /// The space between children.
    fn gap(self, gap: impl Into<Length>) -> Self {
        let gap = gap.into().pixels();
        self.map_frame(|frame| frame.gap(gap))
    }

    /// The space between the edge and the content, on all sides.
    fn padding(self, padding: impl Into<Length>) -> Self {
        let padding = padding.into().pixels();
        self.map_frame(|frame| frame.p(padding))
    }

    /// Sets the width, which a parent then does not shrink.
    fn width(self, width: impl Into<Length>) -> Self {
        let width = width.into().pixels();
        self.map_frame(|frame| frame.w(width).flex_shrink_0())
    }

    /// Sets the height, which a parent then does not shrink.
    fn height(self, height: impl Into<Length>) -> Self {
        let height = height.into().pixels();
        self.map_frame(|frame| frame.h(height).flex_shrink_0())
    }

    /// Rounds the corners.
    fn radius(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().pixels();
        self.map_frame(|frame| frame.rounded(radius))
    }

    /// Takes the free space of the parent, and no more than that.
    fn grow(self) -> Self {
        self.map_frame(|frame| frame.flex_1().min_w_0().min_h_0())
    }

    /// Centers the children across the direction of the layout: vertically in a row, horizontally
    /// in a column.
    fn center(self) -> Self {
        self.map_frame(|frame| frame.items_center())
    }

    /// The colour behind the box.
    fn background(self, color: impl Into<Color>) -> Self {
        let color = color.into();
        self.map_frame(|frame| frame.bg(color.hsla()))
    }

    /// The colour of the text inside.
    fn color(self, color: impl Into<Color>) -> Self {
        let color = color.into();
        self.map_frame(|frame| frame.text_color(color.hsla()))
    }

    /// The size of the text inside.
    fn size(self, size: impl Into<Length>) -> Self {
        let size = size.into().pixels();
        self.map_frame(|frame| frame.text_size(size))
    }

    /// Makes the text inside bold.
    fn bold(self) -> Self {
        self.map_frame(|frame| frame.font_weight(FontWeight::BOLD))
    }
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
