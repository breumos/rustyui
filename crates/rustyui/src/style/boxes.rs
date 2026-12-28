//! The look of a box: its background, border, corners and shadow.

use super::{Style, write, write_some};
use crate::{Background, Color, Length, Number};
use gpui::{
    Bounds, BoxShadow, CursorStyle, Edges, Hsla, Pixels, StyleRefinement, Styled, Window, px, quad,
    transparent_black,
};
use std::borrow::Cow;

/// What the look of a box has besides the values of GPUI.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct More {
    /// The colour of each side that was given one: top, right, bottom, left. The others have the
    /// border colour, which is only set together with all sides.
    pub(crate) sides: [Option<Hsla>; 4],
}

impl More {
    /// Adds the sides of a later look with the style `style`. A border colour in it is for all
    /// sides, and those that it names itself go over that.
    pub(super) fn add(&mut self, later: Option<&Self>, style: &StyleRefinement) {
        if style.border_color.is_some() {
            self.sides = [None; 4];
        }
        for (side, later) in self
            .sides
            .iter_mut()
            .zip(later.map_or([None; 4], |it| it.sides))
        {
            *side = later.or(*side);
        }
    }

    /// Gives `style` the colour of the first side that shows, for what has one border colour, and
    /// the other sides the one it had. Call it when all looks are added.
    pub(super) fn settle(&mut self, style: &mut StyleRefinement) {
        let widths = &style.border_widths;
        let widths = [&widths.top, &widths.right, &widths.bottom, &widths.left];
        let shows = |width: &Option<gpui::AbsoluteLength>| width.is_some_and(|it| !it.is_zero());
        let mut shown = widths.into_iter().zip(self.sides);
        if let Some((_, Some(color))) = shown.find(|(width, _)| shows(width)) {
            for side in &mut self.sides {
                *side = side.or(style.border_color);
            }
            style.border_color = Some(color);
        }
    }

    /// The colours of the sides that show, when they are not all one colour.
    pub(crate) fn apart(&self, border: &gpui::Style, color: Hsla) -> Option<[Hsla; 4]> {
        let widths = &border.border_widths;
        let shown = [widths.top, widths.right, widths.bottom, widths.left];
        let mut colors = [color; 4];
        let mut first = None;
        let mut differ = false;
        for ((color, side), width) in colors.iter_mut().zip(self.sides).zip(shown) {
            *color = side.unwrap_or(*color);
            if !width.is_zero() {
                differ |= first.is_some_and(|first| first != *color);
                first.get_or_insert(*color);
            }
        }
        differ.then_some(colors)
    }
}

/// Paints the sides of a box that are not one colour, on top of what is in it.
pub(crate) fn paint_sides(
    colors: [Hsla; 4],
    style: &gpui::Style,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let rem = window.rem_size();
    let widths = style.border_widths.to_pixels(rem);
    let radii = style
        .corner_radii
        .to_pixels(rem)
        .clamp_radii_for_quad_size(bounds.size);
    let only = |side: usize| {
        let mut sides = Edges::<Pixels>::default();
        match side {
            0 => sides.top = widths.top,
            1 => sides.right = widths.right,
            2 => sides.bottom = widths.bottom,
            _ => sides.left = widths.left,
        }
        sides
    };
    // Where two sides meet, the one that is painted last has the corner.
    for side in [0, 2, 3, 1] {
        let color = colors[side];
        if color.is_transparent() {
            continue;
        }
        window.paint_quad(quad(
            bounds,
            radii,
            transparent_black(),
            only(side),
            color,
            style.border_style,
        ));
    }
}

/// The part of [`Style`] for what a box looks like.
pub trait BoxStyle: Style {
    /// A line around the box, inside its width and height. It is solid, as long as it is not made
    /// [`border_dashed`](BoxStyle::border_dashed).
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).border(1, 0xe4e4e7);
    /// ```
    fn border(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        match width.into().fixed() {
            Some(width) => write(self, |it| it.border(width)).border_color(color),
            None => self,
        }
    }

    /// A line along the top. A side may have a colour of its own; see
    /// [`BoxStyle::border_left`] for where that shows.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).border_top(1, 0xe4e4e7);
    /// ```
    fn border_top(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        side(self, 0, width, color, |it, width| it.border_t(width))
    }

    /// A line along the right. A side may have a colour of its own; see
    /// [`BoxStyle::border_left`] for where that shows.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).border_right(1, 0xe4e4e7);
    /// ```
    fn border_right(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        side(self, 1, width, color, |it, width| it.border_r(width))
    }

    /// A line along the bottom. A side may have a colour of its own; see
    /// [`BoxStyle::border_left`] for where that shows.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).border_bottom(1, 0xe4e4e7);
    /// ```
    fn border_bottom(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        side(self, 2, width, color, |it, width| it.border_b(width))
    }

    /// A line along the left. A side may have a colour of its own: `.border_top(1, red)` and
    /// `.border_bottom(1, blue)` are two colours. That works on `column`, `row`, `grid` and `text`;
    /// where else a box has one colour for all its sides, that of the first of top, right, bottom and
    /// left.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).border_left(2, 0x2563eb).border_bottom(1, 0xe4e4e7);
    /// ```
    fn border_left(self, width: impl Into<Length>, color: impl Into<Color>) -> Self {
        side(self, 3, width, color, |it, width| it.border_l(width))
    }

    /// Only the colour of the line around, of every side. It is for a look that keeps the width the
    /// box has.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).border(1, 0xe4e4e7).hover(|it| it.border_color(0x1d4ed8));
    /// ```
    fn border_color(mut self, color: impl Into<Color>) -> Self {
        let style = self.style_data();
        // It also takes the place of the sides that had their own.
        if let Some(more) = style.rare_mut() {
            more.boxes.sides = [None; 4];
        }
        style.write().border_color(color.into().hsla());
        self
    }

    /// Draws the border as dashes, on every side. A box has one border style.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).border(1, 0xa1a1aa).border_dashed();
    /// ```
    fn border_dashed(self) -> Self {
        write(self, |it| it.border_dashed())
    }

    /// Shadows under the box, which take no room: a preset such as [`Shadow::Medium`], a
    /// [`Shadow::new`], or several in an array, the last one on top.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).shadow(Shadow::Medium);
    /// column(()).shadow([Shadow::new(0, 1, 2, rgba(0x00000020)), Shadow::new(0, 8, 24, rgba(0x00000030))]);
    /// ```
    fn shadow(self, shadow: impl Into<Shadows>) -> Self {
        let Shadows(shadows) = shadow.into();
        write(self, |mut it| {
            it.style().box_shadow = Some(shadows);
            it
        })
    }

    /// How solid the box and what is in it are, from 0 for unseen to 1.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).opacity(0.5);
    /// ```
    fn opacity(self, opacity: impl Number) -> Self {
        write(self, |it| it.opacity(opacity.number().clamp(0., 1.)))
    }

    /// Rounds the corners.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius(8);
    /// ```
    fn radius(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded(radius))
    }

    /// Rounds the two top corners.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius_top(8);
    /// ```
    fn radius_top(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded_t(radius))
    }

    /// Rounds the two bottom corners.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius_bottom(8);
    /// ```
    fn radius_bottom(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded_b(radius))
    }

    /// Rounds the two left corners.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius_left(8);
    /// ```
    fn radius_left(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded_l(radius))
    }

    /// Rounds the two right corners.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius_right(8);
    /// ```
    fn radius_right(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded_r(radius))
    }

    /// Rounds the top left corner.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius_top_left(8);
    /// ```
    fn radius_top_left(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded_tl(radius))
    }

    /// Rounds the top right corner.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius_top_right(8);
    /// ```
    fn radius_top_right(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded_tr(radius))
    }

    /// Rounds the bottom left corner.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius_bottom_left(8);
    /// ```
    fn radius_bottom_left(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded_bl(radius))
    }

    /// Rounds the bottom right corner.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).radius_bottom_right(8);
    /// ```
    fn radius_bottom_right(self, radius: impl Into<Length>) -> Self {
        let radius = radius.into().fixed();
        write_some(self, radius, |it, radius| it.rounded_br(radius))
    }

    /// Rounds the corners as far as the box allows: a circle for a square, a pill for a bar.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).width(32).height(32).radius_full();
    /// ```
    fn radius_full(self) -> Self {
        write(self, |it| it.rounded_full())
    }

    /// What is behind the content of the box: a colour, or a
    /// [`linear_gradient`](crate::linear_gradient).
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).background(0xf4f4f5);
    /// ```
    fn background(mut self, background: impl Into<Background>) -> Self {
        let background = background.into();
        if let Some(ramp) = background.ramp() {
            self.style_data().more().states.ramp = Some(Box::new(ramp));
        }
        write(self, |it| it.bg(background.fill()))
    }

    /// The pointer that shows over the box and what is in it, unless that has one of its own.
    /// Buttons show [`Cursor::Pointer`] already.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(()).cursor(Cursor::Grab);
    /// ```
    fn cursor(self, cursor: Cursor) -> Self {
        write(self, |it| it.cursor(cursor.style()))
    }
}

impl<S: Style> BoxStyle for S {}

/// Sets the width of one side and its colour.
fn side<S: Style>(
    mut it: S,
    which: usize,
    width: impl Into<Length>,
    color: impl Into<Color>,
    set: impl FnOnce(super::InPlace<'_>, Pixels) -> super::InPlace<'_>,
) -> S {
    if let Some(width) = width.into().fixed() {
        let style = it.style_data();
        set(style.write(), width);
        style.more().boxes.sides[which] = Some(color.into().hsla());
    }
    it
}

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
pub struct Shadows(Vec<BoxShadow>);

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

/// The pointer that shows over a box.
///
/// ```
/// # use rustyui::prelude::*;
/// text("Drag me").cursor(Cursor::Grab);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum Cursor {
    /// The usual arrow.
    #[default]
    Default,
    /// A hand with a finger out, over what can be pressed.
    Pointer,
    /// A thin bar, over text.
    Text,
    /// An open hand, over what can be picked up.
    Grab,
    /// A closed hand, while something is carried.
    Grabbing,
    /// A circle with a bar, over what cannot be used now.
    NotAllowed,
    /// A cross, to point at a place.
    Crosshair,
    /// Arrows to the left and the right, over an edge that moves the width.
    ResizeX,
    /// Arrows up and down, over an edge that moves the height.
    ResizeY,
}

impl Cursor {
    fn style(self) -> CursorStyle {
        match self {
            Self::Default => CursorStyle::Arrow,
            Self::Pointer => CursorStyle::PointingHand,
            Self::Text => CursorStyle::IBeam,
            Self::Grab => CursorStyle::OpenHand,
            Self::Grabbing => CursorStyle::ClosedHand,
            Self::NotAllowed => CursorStyle::OperationNotAllowed,
            Self::Crosshair => CursorStyle::Crosshair,
            Self::ResizeX => CursorStyle::ResizeLeftRight,
            Self::ResizeY => CursorStyle::ResizeUpDown,
        }
    }
}
