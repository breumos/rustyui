//! The values that styling methods take: lengths, colours and backgrounds.

use crate::{Read, THEME};
use gpui::{DefiniteLength, Hsla, LinearColorStop, Pixels, Rgba, px, relative};
use std::cell::Cell;

/// A number, whole or not: `i32`, `f32` or `f64`.
pub trait Number: Copy {
    #[doc(hidden)]
    fn number(self) -> f32;
}

macro_rules! numbers {
    ($($kind:ty)*) => {$(
        impl Number for $kind {
            fn number(self) -> f32 {
                self as f32
            }
        }

        impl From<$kind> for Length {
            fn from(pixels: $kind) -> Self {
                Self(Amount::Pixels(pixels as f32))
            }
        }
    )*};
}

numbers! { i32 f32 f64 }

/// How long something is. A plain number is pixels: `.width(200)`. The others are [`percent`],
/// [`rem`], [`FULL`] and [`AUTO`].
///
/// As in CSS, a method leaves a value out that has no meaning there. Only a size can be [`AUTO`],
/// and a border, a corner and a text size cannot be a [`percent`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Length(Amount);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Amount {
    Pixels(f32),
    /// Times the text size of the theme.
    Rem(f32),
    /// Of the parent, from 0 to 1.
    Part(f32),
    Auto,
}

/// All of the parent: the same as `percent(100)`.
pub const FULL: Length = Length(Amount::Part(1.));

/// What the size is without being told: that of the content, or what the layout gives.
/// `.style_if(open, |it| it.height(AUTO))` takes back a height.
pub const AUTO: Length = Length(Amount::Auto);

/// A part of the parent, in percent: `.width(percent(50))`.
#[must_use]
pub fn percent(part: impl Number) -> Length {
    Length(Amount::Part(part.number() / 100.))
}

/// Times the text size of the theme, so it grows with the text: `.padding(rem(1.5))` is 21 pixels
/// with a text size of 14.
#[must_use]
pub fn rem(times: impl Number) -> Length {
    Length(Amount::Rem(times.number()))
}

impl Length {
    /// In pixels, if it does not depend on the parent.
    pub(crate) fn fixed(self) -> Option<Pixels> {
        match self.0 {
            Amount::Pixels(pixels) => Some(px(pixels)),
            Amount::Rem(times) => Some(px(times * THEME.with(|theme| theme.text_size))),
            Amount::Part(_) | Amount::Auto => None,
        }
    }

    /// For what cannot be [`AUTO`].
    pub(crate) fn definite(self) -> Option<DefiniteLength> {
        match self.0 {
            Amount::Part(part) => Some(relative(part)),
            _ => self.fixed().map(Into::into),
        }
    }

    /// For what can be any length.
    pub(crate) fn any(self) -> gpui::Length {
        self.definite().map_or(gpui::Length::Auto, Into::into)
    }

    /// The width of something that fills a box of this width.
    pub(crate) fn inside(self) -> gpui::Length {
        match self.0 {
            Amount::Part(_) => FULL.any(),
            _ => self.any(),
        }
    }
}

/// A colour. Every colour method takes the number `0xRRGGBB` itself, a `Color` or a [`ColorToken`].
/// One that lets what is behind it through is made with [`rgba`] or [`Color::alpha`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color {
    /// `0xRRGGBBAA`.
    rgba: u32,
}

/// No colour at all.
pub const TRANSPARENT: Color = rgba(0x0000_0000);
/// Black.
pub const BLACK: Color = Color::new(0x000000);
/// White.
pub const WHITE: Color = Color::new(0xffffff);

/// A colour from `0xRRGGBBAA`, where the last two digits say how solid it is, from `00` for
/// unseen to `ff`: `rgba(0x2563eb80)` is a half solid blue.
#[must_use]
pub const fn rgba(rgba: u32) -> Color {
    Color { rgba }
}

impl Color {
    /// A colour from `0xRRGGBB`, usable in a `const`.
    #[must_use]
    pub const fn new(rgb: u32) -> Self {
        rgba(rgb << 8 | 0xff)
    }

    /// The same colour, as solid as `alpha` says, from 0 for unseen to 1:
    /// `THEME.get().primary.alpha(0.2)`.
    #[must_use]
    pub const fn alpha(self, alpha: f32) -> Self {
        rgba(self.rgba & 0xffff_ff00 | (alpha.clamp(0., 1.) * 255. + 0.5) as u32)
    }

    pub(crate) fn hsla(self) -> Hsla {
        gpui::rgba(self.rgba).into()
    }

    /// The contrast of this colour on `behind`, from 1 to 21, as defined by WCAG 2. Where `behind`
    /// is not solid, `under` shows through it.
    pub(crate) fn contrast(self, behind: Self, under: Self) -> f32 {
        thread_local! {
            /// The last colours, as a screen asks for the same ones again and again.
            static LAST: Cell<([Color; 3], f32)> = const { Cell::new(([BLACK; 3], 1.)) };
        }
        let (last, ratio) = LAST.get();
        let asked = [self, behind, under];
        if last == asked {
            return ratio;
        }
        let behind = gpui::rgba(under.rgba).blend(gpui::rgba(behind.rgba));
        let seen = behind.blend(gpui::rgba(self.rgba));
        let (a, b) = (luminance(seen) + 0.05, luminance(behind) + 0.05);
        let ratio = a.max(b) / a.min(b);
        LAST.set((asked, ratio));
        ratio
    }

    /// How bright the colour looks where it is solid, from 0 for black to 1 for white, as defined
    /// by WCAG 2.
    pub(crate) fn luminance(self) -> f32 {
        luminance(gpui::rgba(self.rgba))
    }
}

fn luminance(Rgba { r, g, b, .. }: Rgba) -> f32 {
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

impl From<u32> for Color {
    fn from(rgb: u32) -> Self {
        Self::new(rgb)
    }
}

/// A colour of your app with a value for light and one for dark themes. Make one with
/// [`color_token`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ColorToken {
    light: Color,
    dark: Color,
}

/// A colour with a name, as a CSS variable is one: `light` on a light theme and `dark` on a dark
/// one, both `0xRRGGBB`.
///
/// ```
/// use rustyui::prelude::*;
///
/// static BRAND: ColorToken = color_token(0x2563eb, 0x60a5fa);
///
/// fn banner() -> impl View {
///     row(text("New").color(BRAND)).background(BRAND.get().alpha(0.1))
/// }
/// ```
#[must_use]
pub const fn color_token(light: u32, dark: u32) -> ColorToken {
    ColorToken {
        light: Color::new(light),
        dark: Color::new(dark),
    }
}

impl ColorToken {
    /// The colour for the theme on the screen. A widget that reads it is drawn again when the theme
    /// changes.
    #[must_use]
    pub fn get(self) -> Color {
        if THEME.with(|theme| theme.is_dark()) {
            self.dark
        } else {
            self.light
        }
    }
}

impl From<ColorToken> for Color {
    fn from(token: ColorToken) -> Self {
        token.get()
    }
}

/// What is behind the content of a box: any colour, or a [`linear_gradient`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Background(gpui::Background, Option<Ramp>);

/// The parts of a gradient, which GPUI does not give back: its angle and its two stops.
pub(crate) type Ramp = (f32, [LinearColorStop; 2]);

impl Background {
    pub(crate) fn fill(self) -> gpui::Background {
        self.0
    }

    pub(crate) fn ramp(self) -> Option<Ramp> {
        self.1
    }
}

impl<C: Into<Color>> From<C> for Background {
    fn from(color: C) -> Self {
        Self(color.into().hsla().into(), None)
    }
}

/// Two colours that run into each other. Made with [`linear_gradient`].
#[derive(Clone, Copy, PartialEq, Debug)]
#[must_use = "a gradient only shows when it is given to `.background(..)`"]
pub struct Gradient {
    degrees: f32,
    from: Color,
    to: Color,
    start: f32,
    end: f32,
}

/// A background that goes from one colour to another. As in CSS, 0 `degrees` goes up, 90 to the
/// right and 180 down.
///
/// ```
/// use rustyui::prelude::*;
///
/// column(text("Hi")).background(linear_gradient(90, 0x2563eb, 0x7c3aed));
/// ```
pub fn linear_gradient(
    degrees: impl Number,
    from: impl Into<Color>,
    to: impl Into<Color>,
) -> Gradient {
    Gradient {
        degrees: degrees.number(),
        from: from.into(),
        to: to.into(),
        start: 0.,
        end: 100.,
    }
}

impl Gradient {
    /// Where the first colour ends and the second one starts to stand alone, in percent of the way:
    /// `.stops(10, 90)`. Without this it is `.stops(0, 100)`.
    pub fn stops(mut self, start: impl Number, end: impl Number) -> Self {
        self.start = start.number();
        self.end = end.number();
        self
    }
}

impl From<Gradient> for Background {
    fn from(it: Gradient) -> Self {
        let stop = |color: Color, at: f32| gpui::linear_color_stop(color.hsla(), at / 100.);
        let stops = [stop(it.from, it.start), stop(it.to, it.end)];
        Self(
            gpui::linear_gradient(it.degrees, stops[0], stops[1]),
            Some((it.degrees, stops)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug: a colour that is not solid counts as if nothing showed through it, so text that cannot
    /// be read passes.
    #[test]
    fn contrast_is_that_of_the_colours_as_they_are_seen() {
        let near = |a: f32, b: f32| (a - b).abs() < 0.1;
        assert!(near(BLACK.contrast(WHITE, BLACK), 21.));
        assert!(near(BLACK.alpha(0.).contrast(WHITE, BLACK), 1.));
        // Half solid black on white is the same as mid grey, both ways.
        let half = Color::new(0x7f7f7f).contrast(WHITE, WHITE);
        assert!(near(BLACK.alpha(0.5).contrast(WHITE, WHITE), half));
        assert!(near(WHITE.contrast(BLACK.alpha(0.5), WHITE), half));
    }

    #[test]
    fn alpha_changes_only_how_solid_a_colour_is() {
        assert_eq!(Color::new(0x2563eb).alpha(0.5), rgba(0x2563_eb80));
        assert_eq!(rgba(0x2563_eb80).alpha(7.), Color::new(0x2563eb));
    }
}
