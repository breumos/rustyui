//! The look of text.

use super::{Style, write, write_some};
use crate::{Align, Color, Length, Number};
use gpui::{FontWeight, Styled, TextAlign, relative};

/// The part of [`Style`] for the text in a box. What is inside takes these values over.
pub trait WordStyle: Style {
    /// The colour of the text inside.
    fn color(self, color: impl Into<Color>) -> Self {
        let color = color.into();
        write(self, |it| it.text_color(color.hsla()))
    }

    /// The size of the text inside.
    fn size(self, size: impl Into<Length>) -> Self {
        let size = size.into().fixed();
        write_some(self, size, |it, size| it.text_size(size))
    }

    /// Makes the text inside bold.
    fn bold(self) -> Self {
        write(self, |it| it.font_weight(FontWeight::BOLD))
    }

    /// How heavy the text inside is, kept between 100 and 900: 400 is usual and 700 is bold. A font
    /// without that weight uses the nearest one it has.
    fn weight(self, weight: u16) -> Self {
        write(self, |it| {
            it.font_weight(FontWeight(weight.clamp(100, 900).into()))
        })
    }

    /// Slants the text inside.
    fn italic(self) -> Self {
        write(self, |it| it.italic())
    }

    /// Draws a line under the text inside.
    fn underline(self) -> Self {
        write(self, |it| it.underline())
    }

    /// Draws a line through the text inside.
    fn strikethrough(self) -> Self {
        write(self, |it| it.line_through())
    }

    /// Where the lines of the text inside stand in their box. [`Align::Stretch`] and
    /// [`Align::Baseline`] are the same as [`Align::Start`]: there is no justified text.
    fn text_align(self, align: Align) -> Self {
        let align = match align {
            Align::Start | Align::Stretch | Align::Baseline => TextAlign::Left,
            Align::Center => TextAlign::Center,
            Align::End => TextAlign::Right,
        };
        write(self, |it| it.text_align(align))
    }

    /// The height of each line of the text inside, as times its size: `1.5` is a line and a half.
    /// Wrapped text is as high as its lines.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("A long paragraph that wraps.").line_height(1.5);
    /// ```
    fn line_height(self, times: impl Number) -> Self {
        let times = times.number().max(0.);
        write(self, |it| it.line_height(relative(times)))
    }

    /// Keeps the text inside on its lines: it wraps only where it has a line break. A box that is
    /// narrower does not cut it off unless it also has `.overflow_hidden()`, and then it shows only
    /// the start of it. Use [`truncate`](WordStyle::truncate) to end it with an ellipsis instead.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Does not wrap").nowrap().width(80).overflow_hidden();
    /// ```
    fn nowrap(self) -> Self {
        write(self, |it| it.whitespace_nowrap())
    }

    /// Shows the text inside on one line, ending with an ellipsis where the box is too narrow.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("A name that may be longer than its room").truncate();
    /// ```
    fn truncate(self) -> Self {
        write(self, |it| it.whitespace_nowrap().text_ellipsis())
    }

    /// The font family of the text inside, such as `"Menlo"`. A family that is not installed is
    /// replaced by another font.
    fn font(self, family: impl Into<String>) -> Self {
        let family: String = family.into();
        write(self, |it| it.font_family(family))
    }
}

impl<S: Style> WordStyle for S {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weight_is_kept_between_100_and_900() {
        let weight = |weight| crate::look().weight(weight).data().base.text.font_weight;
        assert_eq!(weight(0), Some(FontWeight(100.)));
        assert_eq!(weight(u16::MAX), Some(FontWeight(900.)));
    }
}
