//! Looks that a widget goes through.

use super::{
    Ease, Motion,
    ease::Step,
    motion,
    slots::{SLOTS, Values},
};
use crate::{
    Number,
    style::{Look, boxes::BoxStyle},
};
use std::time::Duration;

/// Looks that a widget goes through, for [`animate`](crate::MotionStyle::animate). Made with
/// [`keyframes`].
#[derive(Clone)]
#[must_use = "keyframes do nothing until they are given to `.animate(..)`"]
pub struct Keyframes {
    /// By their place on the way, from 0 to 1.
    pub(super) frames: Vec<(f32, Values)>,
    motion: Motion,
    /// How often it goes through them. `None` is without an end.
    pub(super) times: Option<u32>,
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
    pub(super) fn goes_as(&self, other: &Self) -> bool {
        let places = |it: &Self| it.frames.iter().map(|(at, _)| *at).collect::<Vec<_>>();
        (self.motion, self.times, self.alternate) == (other.motion, other.times, other.alternate)
            && places(self) == places(other)
    }

    /// Where it is on the way through when `time` is over, or stops at.
    pub(super) fn place(&self, time: Duration) -> Step {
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
    pub(super) fn end(&self) -> f32 {
        let back = self.alternate && self.times.is_some_and(|times| times.is_multiple_of(2));
        if back { 0. } else { 1. }
    }

    /// The look of a widget that has the look `own` by itself, at this place on the way.
    pub(super) fn over(&self, own: Values, place: f32) -> Values {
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
