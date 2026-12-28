//! How a widget moves from one look to another, and through keyframes.
//!
//! [`Moving`] is what a widget with motion keeps from one drawing to the next. Each drawing gives
//! it the look the widget should have, and it gives back the one to draw with now. A widget without
//! motion has none.

mod ease;
mod keyframes;
mod moving;
mod slots;

pub use ease::{Ease, Motion, motion};
pub use keyframes::{Keyframes, keyframes};
pub(crate) use {
    moving::{Moves, Moving, while_text_moves},
    slots::Values,
};

use super::Style;
use std::rc::Rc;

pub(crate) fn transition(moves: &mut Option<Box<Moves>>, motion: impl Into<Motion>) {
    moves.get_or_insert_default().transition = Some(motion.into());
}

pub(crate) fn animate(moves: &mut Option<Box<Moves>>, keyframes: Keyframes) {
    moves.get_or_insert_default().animation = Some(Rc::new(keyframes));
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
        transition(&mut self.style_data().more().states.moves, motion);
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
        animate(&mut self.style_data().more().states.moves, keyframes);
        self
    }
}

impl<S: Style> MotionStyle for S {}
