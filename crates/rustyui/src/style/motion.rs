//! How a widget moves from one look to another, and through keyframes.
//!
//! [`Moving`] is what a widget with motion keeps from one drawing to the next. Each drawing gives
//! it the look the widget should have, and it gives back the one to draw with now. A widget without
//! motion has none.

use super::{
    Look, Style,
    boxes::{self, BoxStyle},
    states,
    values::Ramp,
};
use crate::Number;
use gpui::{
    AbsoluteLength, App, BoxShadow, DefiniteLength, GlobalElementId, Hsla, Refineable, Rgba,
    StyleRefinement, Task, Window, linear_color_stop, linear_gradient, point, px,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/// How the speed changes on the way from one value to the next.
///
/// ```
/// # use rustyui::prelude::*;
/// text("Save").transition(motion(150).ease(Ease::Out));
/// ```
#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[non_exhaustive]
pub enum Ease {
    /// Starts slowly.
    In,
    /// Ends slowly.
    Out,
    /// Starts and ends slowly.
    #[default]
    InOut,
    /// The same speed all the way.
    Linear,
    /// The curve of `cubic-bezier(a, b, c, d)` in CSS. `a` and `c` are kept between 0 and 1. With
    /// `b` or `d` outside of that it goes past the end and comes back.
    Bezier(f32, f32, f32, f32),
}

impl Ease {
    /// How far the value is when the time is at `time`, both from 0 to 1.
    fn at(self, time: f32) -> f32 {
        let (a, b, c, d) = match self {
            Self::Linear => return time,
            Self::In => (0.42, 0., 1., 1.),
            Self::Out => (0., 0., 0.58, 1.),
            Self::InOut => (0.42, 0., 0.58, 1.),
            Self::Bezier(a, b, c, d) => (a.clamp(0., 1.), b, c.clamp(0., 1.), d),
        };
        if ![a, b, c, d].iter().all(|it| it.is_finite()) {
            return time;
        }
        let curve = |one: f32, two: f32, at: f32| {
            let left = 1. - at;
            3. * left * left * at * one + 3. * left * at * at * two + at * at * at
        };
        // The time only grows along the curve, so half of what is left is ruled out each time.
        let (mut low, mut high) = (0., 1.);
        for _ in 0..20 {
            let middle = (low + high) / 2.;
            if curve(a, c, middle) < time {
                low = middle;
            } else {
                high = middle;
            }
        }
        curve(b, d, (low + high) / 2.)
    }
}

/// How long a [`transition`](MotionStyle::transition) takes, and how it goes. Made with
/// [`motion`], or from a number of milliseconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Motion {
    time: Duration,
    delay: Duration,
    ease: Ease,
}

/// A motion of `milliseconds`, to say more about than how long it takes:
///
/// ```
/// use rustyui::prelude::*;
///
/// column(text("Hi"))
///     .hover(|it| it.background(0xf4f4f5))
///     .transition(motion(150).ease(Ease::Out).delay(50));
/// ```
#[must_use]
pub fn motion(milliseconds: u32) -> Motion {
    Motion {
        time: Duration::from_millis(milliseconds.into()),
        delay: Duration::ZERO,
        ease: Ease::default(),
    }
}

impl Motion {
    /// How the speed changes on the way. Without this it is [`Ease::InOut`].
    #[must_use]
    pub fn ease(mut self, ease: Ease) -> Self {
        self.ease = ease;
        self
    }

    /// Waits this many milliseconds before it starts.
    #[must_use]
    pub fn delay(mut self, milliseconds: u32) -> Self {
        self.delay = Duration::from_millis(milliseconds.into());
        self
    }
}

impl From<u32> for Motion {
    fn from(milliseconds: u32) -> Self {
        motion(milliseconds)
    }
}

/// Looks that a widget goes through, for [`animate`](MotionStyle::animate). Made with
/// [`keyframes`].
#[derive(Clone)]
#[must_use = "keyframes do nothing until they are given to `.animate(..)`"]
pub struct Keyframes {
    /// By their place on the way, from 0 to 1.
    frames: Vec<(f32, Values)>,
    motion: Motion,
    /// How often it goes through them. `None` is without an end.
    times: Option<u32>,
    alternate: bool,
}

/// Looks to go through in `milliseconds`:
///
/// ```
/// use rustyui::prelude::*;
///
/// let arrive = keyframes(300)
///     .at(0, |it| it.opacity(0.).padding_top(16))
///     .at(100, |it| it.opacity(1.).padding_top(0));
/// column(text("Hi")).animate(arrive);
/// ```
pub fn keyframes(milliseconds: u32) -> Keyframes {
    Keyframes {
        frames: Vec::new(),
        motion: motion(milliseconds),
        times: Some(1),
        alternate: false,
    }
}

impl Keyframes {
    /// Fades between solid and half solid without an end, for what is still loading.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// row(()).width(120).height(16).background(0xe4e4e7).animate(Keyframes::pulse());
    /// ```
    pub fn pulse() -> Self {
        keyframes(2000)
            .at(50, |it| it.opacity(0.5))
            .ease(Ease::Bezier(0.4, 0., 0.6, 1.))
            .repeat()
    }

    /// Fades in from unseen, once, when the widget appears.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Saved").animate(Keyframes::fade_in());
    /// ```
    pub fn fade_in() -> Self {
        keyframes(200).at(0, |it| it.opacity(0.)).ease(Ease::Out)
    }

    /// How the widget looks when `percent` of the time is over. Between two of these each value
    /// moves from the one to the other. Where no keyframe at 0 or at 100 sets a value, it is that
    /// of the widget itself.
    pub fn at(mut self, percent: impl Number, style: impl FnOnce(Look) -> Look) -> Self {
        let part = percent.number() / 100.;
        let at = if part > 0. { part.min(1.) } else { 0. };
        let look = style(Look::default());
        let data = look.data();
        let rare = data.rare();
        let mut values = Values {
            style: data.base.clone(),
            boxes: rare.map(|it| it.boxes.clone()).unwrap_or_default(),
            ramp: rare.and_then(|it| it.states.ramp.as_deref().copied()),
        };
        values.fill_sides();
        let after = self.frames.partition_point(|(other, _)| *other <= at);
        self.frames.insert(after, (at, values));
        self
    }

    /// Starts again each time it ends.
    pub fn repeat(mut self) -> Self {
        self.times = None;
        self
    }

    /// Goes through them this many times, and at least once.
    pub fn times(mut self, times: u32) -> Self {
        self.times = Some(times.max(1));
        self
    }

    /// Every second time it goes backwards.
    pub fn alternate(mut self) -> Self {
        self.alternate = true;
        self
    }

    /// How the speed changes between one keyframe and the next. Without this it is
    /// [`Ease::InOut`].
    pub fn ease(mut self, ease: Ease) -> Self {
        self.motion.ease = ease;
        self
    }

    /// Waits this many milliseconds before it starts, with the look of the start.
    pub fn delay(mut self, milliseconds: u32) -> Self {
        self.motion = self.motion.delay(milliseconds);
        self
    }

    /// Whether these are the ones that started, though a value in them may have changed.
    fn goes_as(&self, other: &Self) -> bool {
        let places = |it: &Self| it.frames.iter().map(|(at, _)| *at).collect::<Vec<_>>();
        (self.motion, self.times, self.alternate) == (other.motion, other.times, other.alternate)
            && places(self) == places(other)
    }

    /// Where it is on the way through when `time` is over, or stops at.
    fn place(&self, time: Duration) -> Step {
        let time = match time.checked_sub(self.motion.delay) {
            Some(time) => time.as_nanos(),
            None => return Step::Waits(self.motion.delay - time),
        };
        let once = self.motion.time.as_nanos();
        let round = time.checked_div(once);
        match round {
            Some(round) if self.times.is_none_or(|times| round < times.into()) => {
                let at = ((time % once) as f64 / once as f64) as f32;
                let back = self.alternate && round % 2 == 1;
                Step::Moves(if back { 1. - at } else { at })
            }
            _ => Step::Ended,
        }
    }

    /// Where it stands when it is over.
    fn end(&self) -> f32 {
        let back = self.alternate && self.times.is_some_and(|times| times.is_multiple_of(2));
        if back { 0. } else { 1. }
    }

    /// The look of a widget that has the look `own` by itself, at this place on the way.
    fn over(&self, own: Values, place: f32) -> Values {
        let mut shown = own.clone();
        // At the end only what is set there counts. All else is as the widget is by itself.
        let from = if place < 1. { 0. } else { 1. };
        let split = self.frames.partition_point(|(at, _)| *at <= place);
        let (passed, ahead) = self.frames.split_at(split);
        for (_, frame) in passed.iter().filter(|(at, _)| *at >= from) {
            shown.add(frame);
        }
        if place >= 1. {
            return shown;
        }
        for slot in SLOTS {
            let set = |(at, frame): &(f32, Values)| Some((*at, (slot.get)(frame)?));
            let (before, after) = (
                passed.iter().rev().find_map(set),
                ahead.iter().find_map(set),
            );
            if before.is_none() && after.is_none() {
                continue;
            }
            // Where one of the two cannot move, it stays with the one that is passed.
            let (start, from) = before.unwrap_or_else(|| (0., slot.of(&own)));
            let (end, to) = after.unwrap_or_else(|| (1., slot.of(&own)));
            if let (Some(from), Some(to)) = (from, to)
                && let Some(now) =
                    from.toward(&to, self.motion.ease.at((place - start) / (end - start)))
            {
                (slot.set)(&mut shown, now);
            }
        }
        shown
    }
}

/// The part of [`Style`] for motion. Between two looks these values move: colours, a
/// [`linear_gradient`](crate::linear_gradient) to another one, [`opacity`](crate::BoxStyle::opacity),
/// lengths in pixels, and shadows where there are as many before as after. All others switch at once,
/// such as a size that is [`AUTO`](crate::AUTO) or a [`percent`](crate::percent).
///
/// With [`reduce_motion`](crate::DesktopApp::reduce_motion) nothing moves.
pub trait MotionStyle: Style {
    /// Moves a value there when it changes, in this many milliseconds, instead of switching at once.
    /// That is also so when the pointer, a press, the keyboard or a [`group`](crate::StateStyle::group)
    /// changes how it looks. A change on the way starts from what shows then. What appears is there
    /// at once; [`animate`](MotionStyle::animate) can bring it in.
    ///
    /// It is for the widget itself, so it does nothing in the look of a
    /// [`hover`](crate::StateStyle::hover). [`motion`] says more than how long it takes:
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Save").hover(|it| it.color(0x1d4ed8)).transition(150);
    /// text("Save").hover(|it| it.color(0x1d4ed8)).transition(motion(150).ease(Ease::Out).delay(50));
    /// ```
    fn transition(mut self, motion: impl Into<Motion>) -> Self {
        states::transition(&mut self.style_data().more().states, motion);
        self
    }

    /// Goes through `keyframes`, from when the widget appears or gets them, and again when their
    /// time or percentages change. What they set goes over all other looks of the widget. At the
    /// end it stays as the last keyframe leaves it.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// let blink = keyframes(1000).at(0, |it| it.opacity(0.)).at(100, |it| it.opacity(1.));
    /// text("Recording").animate(blink.alternate().repeat());
    /// ```
    fn animate(mut self, keyframes: Keyframes) -> Self {
        states::animate(&mut self.style_data().more().states, keyframes);
        self
    }
}

impl<S: Style> MotionStyle for S {}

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
    fn add(&mut self, later: &Self) {
        self.boxes.add(Some(&later.boxes), &later.style);
        self.style.refine(&later.style);
        self.ramp = later.ramp.or(self.ramp);
    }

    /// Gives each side the colour it shows, so that one that gets its own moves there.
    fn fill_sides(&mut self) {
        for side in &mut self.boxes.sides {
            *side = side.or(self.style.border_color);
        }
    }
}

/// A value on the way.
#[derive(Clone, PartialEq)]
enum Value {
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
    fn toward(&self, to: &Self, part: f32) -> Option<Self> {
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
struct Slot {
    /// What it is where it is set, which is nothing for one that cannot move.
    get: fn(&Values) -> Option<Option<Value>>,
    set: fn(&mut Values, Value),
    unset: Option<Value>,
}

impl Slot {
    /// What the value is in `values`, also where it is not set. Nothing where it cannot move.
    fn of(&self, values: &Values) -> Option<Value> {
        (self.get)(values).unwrap_or_else(|| self.unset.clone())
    }
}

const fn unset<T: Moveable>(_: fn(&Values) -> &Option<T>) -> Option<Value> {
    T::UNSET
}

macro_rules! slots {
    ($($part:ident $(. $field:ident)* $([$side:literal])?),* $(,)?) => {
        static SLOTS: &[Slot] = &[Slot {
            get: background,
            set: set_background,
            unset: Some(Value::Color(UNSEEN)),
        }, $(Slot {
            get: |it| it.$part$(.$field)*$([$side])?.as_ref().map(Moveable::value),
            set: |it, value| it.$part$(.$field)*$([$side])? = Moveable::made(value),
            unset: unset(|it| &it.$part$(.$field)*$([$side])?),
        }),*];
    };
}

/// Where the colour and the size of the text are in [`SLOTS`].
const TEXT: [usize; 2] = [1, 2];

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
    // Of the area of a scroll, which reaches out of its box.
    style.margin.top,
    style.margin.right,
    style.margin.bottom,
    style.margin.left,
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

/// One value that moves.
struct Track {
    slot: &'static Slot,
    from: Value,
    to: Value,
    /// What was drawn last.
    shown: Value,
    since: Instant,
    motion: Motion,
}

/// What a motion does at a moment.
enum Step {
    /// Starts when this much time is over.
    Waits(Duration),
    /// Is at this place, from 0 to 1.
    Moves(f32),
    Ended,
}

impl Motion {
    fn place(self, time: Duration) -> Step {
        let Some(time) = time.checked_sub(self.delay) else {
            return Step::Waits(self.delay - time);
        };
        if time < self.time {
            Step::Moves(time.as_secs_f32() / self.time.as_secs_f32())
        } else {
            Step::Ended
        }
    }
}

/// When the next drawing is due.
#[derive(Default)]
struct Due {
    now: bool,
    later: Option<Duration>,
}

impl Due {
    fn after(&mut self, step: &Step) {
        match *step {
            Step::Waits(time) => {
                self.later = Some(self.later.map_or(time, |other| other.min(time)));
            }
            Step::Moves(_) => self.now = true,
            Step::Ended => {}
        }
    }
}

thread_local! {
    /// Whether the text around what is laid out changed by a motion since the last drawing.
    static TEXT_MOVES: Cell<bool> = const { Cell::new(false) };
}

/// The motion of a widget.
#[derive(Clone, Default)]
pub(crate) struct Moves {
    pub(crate) transition: Option<Motion>,
    pub(crate) animation: Option<Rc<Keyframes>>,
}

impl Moves {
    pub(crate) fn add(&mut self, later: Self) {
        self.transition = later.transition.or(self.transition);
        self.animation = later.animation.or(self.animation.take());
    }
}

/// What a widget with motion keeps from one drawing to the next.
#[derive(Default)]
pub(crate) struct Moving {
    /// The look it had to move to in the last drawing, if it has a transition.
    target: Option<Values>,
    /// Whether the colour and the size of the text in it are those of the text around.
    inherits: [bool; 2],
    tracks: Vec<Track>,
    /// The keyframes it goes through, and since when.
    began: Option<(Rc<Keyframes>, Instant)>,
    /// The colour and the size of the text that was drawn last.
    text: Option<(Option<Hsla>, Option<AbsoluteLength>)>,
    /// Draws again when a delay is over.
    wake: Option<Task<()>>,
}

impl Moving {
    /// What the element `id` keeps.
    pub(crate) fn of(id: &GlobalElementId, window: &mut Window) -> Rc<RefCell<Self>> {
        window.with_element_state(id, |held: Option<Rc<RefCell<Self>>>, _| {
            let held = held.unwrap_or_default();
            (held.clone(), held)
        })
    }

    /// The values to draw with now for a widget that should look like `target`, and whether the
    /// text in it moves. Asks for the next drawing if there is more to come.
    pub(crate) fn step(
        &mut self,
        moves: &Moves,
        mut target: Values,
        window: &mut Window,
        cx: &App,
    ) -> (Values, bool) {
        let now = cx.background_executor().now();
        let still = cx.reduce_motion();
        let mut due = Due::default();

        // The text takes its colour and size from around the widget, and moves when they change.
        let around = window.text_style();
        let own = &mut target.style.text;
        let inherits = [own.color.is_none(), own.font_size.is_none()];
        own.color.get_or_insert(around.color);
        own.font_size.get_or_insert(around.font_size);
        let inherited = std::mem::replace(&mut self.inherits, inherits);
        if TEXT_MOVES.get()
            && let Some(before) = &mut self.target
        {
            // Around it they are on their way already. It goes along, and does not lag behind.
            for at in 0..2 {
                let slot = &SLOTS[TEXT[at]];
                if inherited[at]
                    && inherits[at]
                    && let Some(value) = slot.of(&target)
                {
                    for track in &mut self.tracks {
                        if std::ptr::eq(track.slot, slot) {
                            track.to = value.clone();
                        }
                    }
                    (slot.set)(before, value);
                }
            }
        }
        target.fill_sides();

        match moves.transition {
            Some(motion) => self.transit(motion, still, &mut target, now, &mut due),
            None => (self.target, self.tracks) = (None, Vec::new()),
        }
        match &moves.animation {
            Some(keyframes) => {
                let began = self
                    .began
                    .take()
                    .filter(|(before, _)| before.goes_as(keyframes))
                    .map_or(now, |(_, since)| since);
                self.began = Some((keyframes.clone(), began));
                let step = match keyframes.times {
                    _ if keyframes.frames.is_empty() => None,
                    // One without an end stands still with the look of the widget itself.
                    None if still => None,
                    Some(_) if still => Some(Step::Ended),
                    _ => Some(keyframes.place(now.saturating_duration_since(began))),
                };
                if let Some(step) = step {
                    due.after(&step);
                    let place = match step {
                        Step::Waits(_) => 0.,
                        Step::Moves(place) => place,
                        Step::Ended => keyframes.end(),
                    };
                    target = keyframes.over(target, place);
                }
            }
            None => self.began = None,
        }

        let text = (target.style.text.color, target.style.text.font_size);
        let text_moves = self.text.replace(text).is_some_and(|before| before != text);
        self.ask(&due, window, cx);
        target.boxes.settle(&mut target.style);
        (target, text_moves)
    }

    /// Moves what changed since the last drawing, and gives `target` the values on the way.
    fn transit(
        &mut self,
        motion: Motion,
        still: bool,
        target: &mut Values,
        now: Instant,
        due: &mut Due,
    ) {
        if still {
            self.tracks.clear();
        } else if let Some(before) = &self.target
            && before != target
        {
            for slot in SLOTS {
                let (old, new) = (slot.of(before), slot.of(target));
                if old == new {
                    continue;
                }
                let on_the_way = self
                    .tracks
                    .iter()
                    .position(|track| std::ptr::eq(track.slot, slot))
                    .map(|at| self.tracks.swap_remove(at).shown);
                if let (Some(from), Some(to)) = (on_the_way.or(old), new)
                    && from != to
                    && from.toward(&to, 0.).is_some()
                {
                    self.tracks.push(Track {
                        slot,
                        shown: from.clone(),
                        from,
                        to,
                        since: now,
                        motion,
                    });
                }
            }
        }
        self.target = Some(target.clone());
        self.tracks.retain_mut(|track| {
            let step = track
                .motion
                .place(now.saturating_duration_since(track.since));
            due.after(&step);
            match step {
                Step::Waits(_) => {}
                Step::Moves(time) => {
                    let part = track.motion.ease.at(time);
                    if let Some(shown) = track.from.toward(&track.to, part) {
                        track.shown = shown;
                    }
                }
                Step::Ended => return false,
            }
            (track.slot.set)(target, track.shown.clone());
            true
        });
    }

    /// Asks for the next drawing: at once while something moves, and else when a delay is over.
    fn ask(&mut self, due: &Due, window: &mut Window, cx: &App) {
        self.wake = None;
        if due.now {
            window.request_animation_frame();
        } else if let Some(time) = due.later {
            let view = window.current_view();
            let timer = cx.background_executor().timer(time);
            self.wake = Some(window.spawn(cx, async move |cx| {
                timer.await;
                // The window can be closed by now, and then there is nothing to draw.
                cx.update(|_, cx| cx.notify(view)).ok();
            }));
        }
    }
}

/// Runs `f`, the layout or prepaint of what is in a widget whose text moves.
pub(crate) fn while_text_moves<R>(f: impl FnOnce() -> R) -> R {
    let before = TEXT_MOVES.replace(true);
    let result = f();
    TEXT_MOVES.set(before);
    result
}
