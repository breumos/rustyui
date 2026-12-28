//! Shadows under a box.

use crate::{Color, Number};
use gpui::{BoxShadow, px};
use std::borrow::Cow;

/// How far a box seems to stand above what is under it. A preset, or one made with
/// [`Shadow::new`].
///
/// ```
/// # use rustyui::prelude::*;
/// let ring = Shadow::new(0, 0, 0, 0x2563eb).spread(3);
/// let hollow = Shadow::new(0, 2, 6, rgba(0x00000040)).inset();
/// ```
#[derive(Clone, PartialEq, Debug)]
pub struct Shadow(Cow<'static, [Layer]>);

/// One shadow of CSS: where it falls, how far it is blurred and spread, and its colour.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Layer {
    x: f32,
    y: f32,
    blur: f32,
    spread: f32,
    color: Color,
    inset: bool,
}

const fn layer(y: f32, blur: f32, spread: f32, alpha: f32) -> Layer {
    Layer {
        x: 0.,
        y,
        blur,
        spread,
        color: crate::BLACK.alpha(alpha),
        inset: false,
    }
}

const SMALL: [Layer; 2] = [layer(1., 3., 0., 0.1), layer(1., 2., -1., 0.1)];
const MEDIUM: [Layer; 2] = [layer(4., 6., -1., 0.1), layer(2., 4., -2., 0.1)];
const LARGE: [Layer; 2] = [layer(10., 15., -3., 0.1), layer(4., 6., -4., 0.1)];

#[allow(non_upper_case_globals)]
impl Shadow {
    /// Just above, for a card.
    pub const Small: Self = Self(Cow::Borrowed(&SMALL));
    /// For what floats, such as a menu.
    pub const Medium: Self = Self(Cow::Borrowed(&MEDIUM));
    /// For what covers the page.
    pub const Large: Self = Self(Cow::Borrowed(&LARGE));
}

impl Shadow {
    /// A shadow moved `x` to the right and `y` down, blurred over `blur` pixels. A negative `x` or
    /// `y` moves it the other way.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).shadow(Shadow::new(0, 4, 12, rgba(0x00000033)));
    /// ```
    pub fn new(x: impl Number, y: impl Number, blur: impl Number, color: impl Into<Color>) -> Self {
        Self(Cow::Owned(vec![Layer {
            x: x.number(),
            y: y.number(),
            blur: blur.number().max(0.),
            spread: 0.,
            color: color.into(),
            inset: false,
        }]))
    }

    /// Makes the shadow `spread` pixels wider on every side, or narrower when it is negative. On a
    /// preset it changes each of its shadows.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// Shadow::new(0, 0, 0, 0x2563eb).spread(3);
    /// ```
    #[must_use]
    pub fn spread(mut self, spread: impl Number) -> Self {
        let spread = spread.number();
        for layer in self.0.to_mut() {
            layer.spread += spread;
        }
        self
    }

    /// Draws the shadow inside the box, over its background. On a preset it changes each of its
    /// shadows.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// Shadow::new(0, 2, 6, rgba(0x00000040)).inset();
    /// ```
    #[must_use]
    pub fn inset(mut self) -> Self {
        for layer in self.0.to_mut() {
            layer.inset = true;
        }
        self
    }
}

/// The shadows of a box: one [`Shadow`], or several in an array or a `Vec`.
#[derive(Clone, Debug, PartialEq)]
pub struct Shadows(pub(super) Vec<BoxShadow>);

impl From<Shadow> for Shadows {
    fn from(shadow: Shadow) -> Self {
        Self(shadow.0.iter().map(Layer::gpui).collect())
    }
}

impl<const N: usize> From<[Shadow; N]> for Shadows {
    fn from(shadows: [Shadow; N]) -> Self {
        Self::from(Vec::from(shadows))
    }
}

impl From<Vec<Shadow>> for Shadows {
    fn from(shadows: Vec<Shadow>) -> Self {
        let layers = shadows.iter().flat_map(|shadow| &*shadow.0);
        Self(layers.map(Layer::gpui).collect())
    }
}

impl Layer {
    fn gpui(&self) -> BoxShadow {
        let mut shadow = BoxShadow::new(px(self.x), px(self.y), self.color.hsla())
            .blur_radius(px(self.blur))
            .spread_radius(px(self.spread));
        shadow.inset = self.inset;
        shadow
    }
}
