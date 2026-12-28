//! How long a motion takes, and how the speed changes on the way.

use std::time::Duration;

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
    pub(super) fn at(self, time: f32) -> f32 {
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

/// How long a [`transition`](crate::MotionStyle::transition) takes, and how it goes. Made with
/// [`motion`], or from a number of milliseconds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Motion {
    pub(super) time: Duration,
    pub(super) delay: Duration,
    pub(super) ease: Ease,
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

/// What a motion does at a moment.
pub(super) enum Step {
    /// Starts when this much time is over.
    Waits(Duration),
    /// Is at this place, from 0 to 1.
    Moves(f32),
    Ended,
}

impl Motion {
    pub(super) fn place(self, time: Duration) -> Step {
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
