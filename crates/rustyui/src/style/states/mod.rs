//! How a widget looks while something is so: under the pointer, pressed, with the keyboard, or
//! while the pointer is over a group it is in.
//!
//! [`applying`] is the one step that says which looks count now. A transition that moves between
//! looks starts from what it gives.

mod looks;
mod more;
mod pointer;
mod stated;

pub use more::More;
pub(crate) use {
    looks::Looks,
    pointer::Pointed,
    stated::{Room, Stated},
};

use super::{Look, Style};
use crate::mount::{Spot, id_at};
use gpui::{ElementId, Styled};
use std::hash::Hash;

/// The id of a box that is at `spot`, if there is one, or `name` as it is.
pub(crate) fn id_of<N: Hash + Into<ElementId>>(spot: Option<Spot>, name: N) -> ElementId {
    match spot {
        Some(spot) => id_at(spot, &name),
        None => name.into(),
    }
}

pub(crate) fn refine(slot: &mut Option<Look>, style: impl FnOnce(Look) -> Look) {
    *slot = Some(style(slot.take().unwrap_or_default()));
}

/// The part of [`Style`] for looks that only show at times. Every widget with a [`Style`] has it.
/// A look is a [`Look`](crate::Look): the closure gets an empty one and writes what is to change.
///
/// Where several apply at once, the later wins: `group_hover`, `hover`, `group_active`, `active`.
/// Only what a look sets changes, so a widget keeps its other values while the pointer is over it.
pub trait StateStyle: Style {
    /// How it looks while the pointer is over it. A layer in front of it, such as a dialog, keeps
    /// the pointer from it.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// text("Save").hover(|it| it.color(0x1d4ed8));
    /// ```
    fn hover(mut self, style: impl FnOnce(Look) -> Look) -> Self {
        refine(&mut self.style_data().more().states.hover, style);
        self
    }

    /// How it looks while the mouse button is held down on it. It goes over the
    /// [`hover`](Self::hover) look.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("Save")).active(|it| it.opacity(0.7));
    /// ```
    fn active(mut self, style: impl FnOnce(Look) -> Look) -> Self {
        refine(&mut self.style_data().more().states.active, style);
        self
    }

    /// Makes this the group of what is inside it: [`group_hover`](Self::group_hover) and
    /// [`group_active`](Self::group_active) of the widgets inside follow the pointer over this
    /// one. Where groups stand in groups, the nearest one counts.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("Title").group_hover(|it| it.color(0x1d4ed8))).group();
    /// ```
    fn group(mut self) -> Self {
        self.style_data().more().states.group = true;
        self
    }

    /// How it looks while the pointer is over the nearest group around it, which is set with
    /// [`group`](Self::group). Without a group around, it never shows. A group that has this look
    /// itself follows the group around it.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("Title").group_hover(|it| it.bold())).group();
    /// ```
    fn group_hover(mut self, style: impl FnOnce(Look) -> Look) -> Self {
        refine(&mut self.style_data().more().states.group_hover, style);
        self
    }

    /// How it looks while the mouse button is held down on the nearest group around it. It goes
    /// over the [`hover`](Self::hover) look but not over [`active`](Self::active).
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// column(text("Title").group_active(|it| it.opacity(0.7))).group();
    /// ```
    fn group_active(mut self, style: impl FnOnce(Look) -> Look) -> Self {
        refine(&mut self.style_data().more().states.group_active, style);
        self
    }
}

impl<S: Style> StateStyle for S {}

/// The looks and the motion of a control that is not a [`Style`] widget, kept in its field
/// `states`: `hover`, `active` and `focus_visible`, which a disabled control does not take, and
/// `transition` and `animate`.
macro_rules! control_states {
    ($widget:ty) => {
        impl $widget {
            /// How it looks while the pointer is over it. It goes over its own hover look.
            ///
            /// ```
            /// # use rustyui::prelude::*;
            /// button("Save").hover(|it| it.background(0x1d4ed8));
            /// ```
            pub fn hover(mut self, style: impl FnOnce($crate::Look) -> $crate::Look) -> Self {
                $crate::style::states::refine(
                    &mut self.states.get_or_insert_default().hover,
                    style,
                );
                self
            }

            /// How it looks while the mouse button is held down on it.
            ///
            /// ```
            /// # use rustyui::prelude::*;
            /// button("Save").active(|it| it.opacity(0.7));
            /// ```
            pub fn active(mut self, style: impl FnOnce($crate::Look) -> $crate::Look) -> Self {
                $crate::style::states::refine(
                    &mut self.states.get_or_insert_default().active,
                    style,
                );
                self
            }

            /// How it looks while the keyboard is on it, until a press. This replaces the ring that
            /// shows there, unless it changes nothing that can be seen.
            ///
            /// ```
            /// # use rustyui::prelude::*;
            /// button("Save").focus_visible(|it| it.border(2, 0x1d4ed8));
            /// ```
            pub fn focus_visible(
                mut self,
                style: impl FnOnce($crate::Look) -> $crate::Look,
            ) -> Self {
                $crate::style::states::refine(
                    &mut self.states.get_or_insert_default().focus_visible,
                    style,
                );
                self
            }

            /// Moves a value there when it changes, in this many milliseconds, also under the
            /// pointer and while pressed. See
            /// [`MotionStyle::transition`]($crate::MotionStyle::transition) for what moves.
            ///
            /// ```
            /// # use rustyui::prelude::*;
            /// button("Save").hover(|it| it.background(0x1d4ed8)).transition(150);
            /// ```
            pub fn transition(mut self, motion: impl Into<$crate::Motion>) -> Self {
                $crate::style::motion::transition(
                    &mut self.states.get_or_insert_default().moves,
                    motion,
                );
                self
            }

            /// Goes through `keyframes`, as [`MotionStyle::animate`]($crate::MotionStyle::animate)
            /// does.
            ///
            /// ```
            /// # use rustyui::prelude::*;
            /// button("Save").animate(Keyframes::fade_in());
            /// ```
            pub fn animate(mut self, keyframes: $crate::Keyframes) -> Self {
                $crate::style::motion::animate(
                    &mut self.states.get_or_insert_default().moves,
                    keyframes,
                );
                self
            }
        }
    };
}
pub(crate) use control_states;

/// A look of one background colour.
pub(crate) fn background(color: impl Into<gpui::Fill>) -> Look {
    let color = color.into();
    super::write(Look::default(), |it| it.bg(color))
}

/// The look of a button while it is pressed: a background colour and how solid it is, if any.
pub(crate) fn pressed(color: Option<gpui::Hsla>, fade: Option<f32>) -> Option<Look> {
    (color.is_some() || fade.is_some()).then(|| {
        super::write(Look::default(), |mut it| {
            if let Some(color) = color {
                it = it.bg(color);
            }
            if let Some(fade) = fade {
                it = it.opacity(fade);
            }
            it
        })
    })
}
