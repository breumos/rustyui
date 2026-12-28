//! The values of a style that can move, and what is between two of them.

use crate::style::{boxes, layout, values::Ramp};
use gpui::{
    AbsoluteLength, BoxShadow, DefiniteLength, Hsla, Rgba, StyleRefinement, linear_color_stop,
    linear_gradient, point, px,
};

/// Everything that can move, and all that goes with it.
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Values {
    pub(crate) style: StyleRefinement,
    pub(crate) boxes: boxes::More,
    /// The parts of the background, if it is a gradient. One that is left over from below another
    /// background does not count.
    pub(crate) ramp: Option<Ramp>,
}

impl Values {
    pub(super) fn add(&mut self, later: &Self) {
        self.boxes.add(Some(&later.boxes), &later.style);
        layout::lay_over(&mut self.style, &later.style);
        self.ramp = later.ramp.or(self.ramp);
    }

    /// Gives each side the colour it shows, so that one that gets its own moves there.
    pub(super) fn fill_sides(&mut self) {
        for side in &mut self.boxes.sides {
            *side = side.or(self.style.border_color);
        }
    }
}

/// A value on the way.
#[derive(Clone, PartialEq)]
pub(super) enum Value {
    Number(f32),
    Color(Hsla),
    Gradient(Ramp),
    Shadows(Vec<BoxShadow>),
}

/// Between two numbers. What is not negative at both ends is never negative on the way, also when
/// the way goes past the end.
fn between(from: f32, to: f32, part: f32) -> f32 {
    let now = from + (to - from) * part;
    if from >= 0. && to >= 0. {
        now.max(0.)
    } else {
        now
    }
}

/// Between two colours, as CSS does: one that is not seen has no part in how the other looks.
fn mixed(from: Hsla, to: Hsla, part: f32) -> Hsla {
    let (from, to) = (Rgba::from(from), Rgba::from(to));
    let a = between(from.a, to.a, part).min(1.);
    let channel = |one: f32, two: f32| {
        if a > 0. {
            (between(one * from.a, two * to.a, part) / a).min(1.)
        } else {
            two
        }
    };
    Rgba {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
        a,
    }
    .into()
}

impl Value {
    /// The value `part` of the way to `to`, unless it cannot move there.
    pub(super) fn toward(&self, to: &Self, part: f32) -> Option<Self> {
        Some(match (self, to) {
            (Self::Number(from), Self::Number(to)) => Self::Number(between(*from, *to, part)),
            (Self::Color(from), Self::Color(to)) => Self::Color(mixed(*from, *to, part)),
            (Self::Gradient((from, start)), Self::Gradient((to, end))) => {
                let stop = |at: usize| {
                    let (start, end) = (start[at], end[at]);
                    linear_color_stop(
                        mixed(start.color, end.color, part),
                        between(start.percentage, end.percentage, part),
                    )
                };
                Self::Gradient((from + (to - from) * part, [stop(0), stop(1)]))
            }
            (Self::Shadows(from), Self::Shadows(to)) if from.len() == to.len() => {
                let pairs = from.iter().zip(to);
                if pairs.clone().any(|(from, to)| from.inset != to.inset) {
                    return None;
                }
                let shadows = pairs.map(|(from, to)| {
                    let length = |from: gpui::Pixels, to: gpui::Pixels| {
                        px(between(from.into(), to.into(), part))
                    };
                    BoxShadow {
                        color: mixed(from.color, to.color, part),
                        offset: point(
                            length(from.offset.x, to.offset.x),
                            length(from.offset.y, to.offset.y),
                        ),
                        blur_radius: length(from.blur_radius, to.blur_radius),
                        spread_radius: length(from.spread_radius, to.spread_radius),
                        inset: to.inset,
                    }
                });
                Self::Shadows(shadows.collect())
            }
            _ => return None,
        })
    }
}

/// A kind of style value that can move, or some of whose values can.
trait Moveable: Sized {
    /// What it is where it is not set, if it can move from there.
    const UNSET: Option<Value>;
    fn value(&self) -> Option<Value>;
    fn made(value: Value) -> Option<Self>;
}

fn number(value: Value) -> Option<f32> {
    match value {
        Value::Number(number) => Some(number),
        _ => None,
    }
}

/// The opacity.
impl Moveable for f32 {
    const UNSET: Option<Value> = Some(Value::Number(1.));

    fn value(&self) -> Option<Value> {
        self.is_finite().then_some(Value::Number(*self))
    }

    fn made(value: Value) -> Option<Self> {
        number(value).map(|opacity| opacity.min(1.))
    }
}

impl Moveable for AbsoluteLength {
    const UNSET: Option<Value> = Some(Value::Number(0.));

    fn value(&self) -> Option<Value> {
        match self {
            Self::Pixels(pixels) => f32::from(*pixels).value(),
            Self::Rems(_) => None,
        }
    }

    fn made(value: Value) -> Option<Self> {
        number(value).map(|pixels| px(pixels).into())
    }
}

impl Moveable for DefiniteLength {
    const UNSET: Option<Value> = Some(Value::Number(0.));

    fn value(&self) -> Option<Value> {
        match self {
            Self::Absolute(length) => length.value(),
            Self::Fraction(_) => None,
        }
    }

    fn made(value: Value) -> Option<Self> {
        AbsoluteLength::made(value).map(Into::into)
    }
}

/// A size or an offset, which is `auto` where it is not set.
impl Moveable for gpui::Length {
    const UNSET: Option<Value> = None;

    fn value(&self) -> Option<Value> {
        match self {
            Self::Definite(length) => length.value(),
            Self::Auto => None,
        }
    }

    fn made(value: Value) -> Option<Self> {
        AbsoluteLength::made(value).map(Into::into)
    }
}

const UNSEEN: Hsla = gpui::transparent_black();

impl Moveable for Hsla {
    const UNSET: Option<Value> = Some(Value::Color(UNSEEN));

    fn value(&self) -> Option<Value> {
        Some(Value::Color(*self))
    }

    fn made(value: Value) -> Option<Self> {
        match value {
            Value::Color(color) => Some(color),
            _ => None,
        }
    }
}

fn background(values: &Values) -> Option<Option<Value>> {
    let gpui::Fill::Color(shown) = values.style.background.as_ref()?;
    let of_ramp = |(degrees, [from, to]): Ramp| linear_gradient(degrees, from, to);
    Some(match shown.as_solid() {
        Some(color) => Some(Value::Color(color)),
        None => values
            .ramp
            .filter(|ramp| of_ramp(*ramp) == *shown)
            .map(Value::Gradient),
    })
}

fn set_background(values: &mut Values, value: Value) {
    let background = match value {
        Value::Color(color) => color.into(),
        Value::Gradient((degrees, [from, to])) => linear_gradient(degrees, from, to),
        _ => return,
    };
    values.style.background = Some(background.into());
}

impl Moveable for Vec<BoxShadow> {
    const UNSET: Option<Value> = Some(Value::Shadows(Vec::new()));

    fn value(&self) -> Option<Value> {
        Some(Value::Shadows(self.clone()))
    }

    fn made(value: Value) -> Option<Self> {
        match value {
            Value::Shadows(shadows) => Some(shadows),
            _ => None,
        }
    }
}

/// One value of a style that can move.
pub(super) struct Slot {
    /// What it is where it is set, which is nothing for one that cannot move.
    pub(super) get: fn(&Values) -> Option<Option<Value>>,
    pub(super) set: fn(&mut Values, Value),
    unset: Option<Value>,
    /// What it is called in [`slots!`], to check where the text is.
    name: &'static str,
}

impl Slot {
    /// What the value is in `values`, also where it is not set. Nothing where it cannot move.
    pub(super) fn of(&self, values: &Values) -> Option<Value> {
        (self.get)(values).unwrap_or_else(|| self.unset.clone())
    }
}

const fn unset<T: Moveable>(_: fn(&Values) -> &Option<T>) -> Option<Value> {
    T::UNSET
}

macro_rules! slots {
    ($($part:ident $(. $field:ident)* $([$side:literal])?),* $(,)?) => {
        pub(super) static SLOTS: &[Slot] = &[Slot {
            get: background,
            set: set_background,
            unset: Some(Value::Color(UNSEEN)),
            name: "background",
        }, $(Slot {
            name: stringify!($part$(.$field)*$([$side])?),
            get: |it| it.$part$(.$field)*$([$side])?.as_ref().map(Moveable::value),
            set: |it, value| it.$part$(.$field)*$([$side])? = Moveable::made(value),
            unset: unset(|it| &it.$part$(.$field)*$([$side])?),
        }),*];
    };
}

/// Where the colour and the size of the text are in [`SLOTS`].
pub(super) const TEXT_COLOR: usize = 1;
pub(super) const TEXT_SIZE: usize = 2;

const _: () = {
    assert!(same(SLOTS[TEXT_COLOR].name, "style.text.color"));
    assert!(same(SLOTS[TEXT_SIZE].name, "style.text.font_size"));
};

const fn same(one: &str, other: &str) -> bool {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    if one.len() != other.len() {
        return false;
    }
    let mut at = 0;
    while at < one.len() {
        if one[at] != other[at] {
            return false;
        }
        at += 1;
    }
    true
}

slots! {
    style.text.color,
    style.text.font_size,
    style.opacity,
    style.border_color,
    boxes.sides[0],
    boxes.sides[1],
    boxes.sides[2],
    boxes.sides[3],
    style.box_shadow,
    style.size.width,
    style.size.height,
    style.min_size.width,
    style.min_size.height,
    style.max_size.width,
    style.max_size.height,
    style.flex_basis,
    style.padding.top,
    style.padding.right,
    style.padding.bottom,
    style.padding.left,
    style.gap.width,
    style.gap.height,
    style.inset.top,
    style.inset.right,
    style.inset.bottom,
    style.inset.left,
    style.border_widths.top,
    style.border_widths.right,
    style.border_widths.bottom,
    style.border_widths.left,
    style.corner_radii.top_left,
    style.corner_radii.top_right,
    style.corner_radii.bottom_right,
    style.corner_radii.bottom_left,
}
