//! How a widget looks while something is so: under the pointer, pressed, with the keyboard.

use super::{Look, Style};

/// The looks that only show at times, and what moves between them.
#[derive(Clone, Default)]
pub(crate) struct More {
    pub(crate) hover: Option<Look>,
    pub(crate) active: Option<Look>,
}

impl More {
    pub(super) fn add(&mut self, later: Self) {
        for (mine, later) in [
            (&mut self.hover, later.hover),
            (&mut self.active, later.active),
        ] {
            if let Some(later) = later {
                *mine = Some(mine.take().unwrap_or_default().look(later));
            }
        }
    }
}

/// The part of [`Style`] for looks that only show at times.
pub trait StateStyle: Style {}

impl<S: Style> StateStyle for S {}
