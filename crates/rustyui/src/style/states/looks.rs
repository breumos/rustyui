//! What a box with looks that show at times keeps from its layout to its painting.

use super::{
    more::{More, applying, marks_focus},
    pointer::{Pointed, Tracker},
};
use crate::{
    order::set_index,
    style::{
        boxes,
        motion::{Moving, Values, while_text_moves},
    },
};
use gpui::{App, GlobalElementId, StyleRefinement, Window};

/// What a box with looks that show at times keeps from its layout to its painting. One word, and
/// nothing behind it for a box without such looks.
#[derive(Default)]
pub(crate) struct Looks(Option<Box<Kept>>);

struct Kept {
    applied: Option<(StyleRefinement, boxes::More)>,
    /// Whether the text in it moves.
    text_moves: bool,
    /// Whether the look for the keyboard is one that can be seen, and shows now.
    marks_focus: bool,
    /// Of a look that counts now.
    index: Option<u16>,
    tracker: Option<Tracker>,
}

impl Looks {
    /// What counts now for a box with `base` and `more`, if `id` is its id.
    #[inline]
    pub(crate) fn of(
        base: &StyleRefinement,
        more: Option<&crate::style::More>,
        id: Option<&GlobalElementId>,
        window: &mut Window,
        cx: &App,
    ) -> Self {
        match (more, id) {
            (Some(more), Some(id)) => {
                Self::kept(base, &more.states, Some(&more.boxes), id, false, window, cx)
            }
            _ => Self::default(),
        }
    }

    /// The same for an element of GPUI, which has no more than its style.
    pub(crate) fn of_native(
        base: &StyleRefinement,
        states: &More,
        id: &GlobalElementId,
        focus_visible: bool,
        window: &mut Window,
        cx: &App,
    ) -> Self {
        Self::kept(base, states, None, id, focus_visible, window, cx)
    }

    fn kept(
        base: &StyleRefinement,
        more: &More,
        boxes: Option<&boxes::More>,
        id: &GlobalElementId,
        focus_visible: bool,
        window: &mut Window,
        cx: &App,
    ) -> Self {
        let tracker = more.watches().then(|| Tracker::of(id, window));
        let mut now = tracker
            .as_ref()
            .map(|it| it.now(window))
            .unwrap_or_default();
        now.focus_visible = focus_visible && more.focus_visible.is_some();
        let mut applied = applying(more, now, base, boxes);
        let marks_focus = marks_focus(more, now, (base, boxes), &applied, window);
        let mut text_moves = false;
        if let Some(moves) = more.moves.as_deref() {
            let (style, boxes) = applied
                .take()
                .unwrap_or_else(|| (base.clone(), boxes.cloned().unwrap_or_default()));
            let target = Values {
                style,
                boxes,
                ramp: more.ramp_of(now),
            };
            let moving = Moving::of(id, window);
            let (shown, text) = moving.borrow_mut().step(moves, target, window, cx);
            applied = Some((shown.style, shown.boxes));
            text_moves = text;
        }
        Self(Some(Box::new(Kept {
            applied,
            text_moves,
            marks_focus,
            index: more.index(now),
            tracker,
        })))
    }

    /// Tells the parent the index of the box, which is `own` where no look has one. Call it at the
    /// end of the layout of the box.
    #[inline]
    pub(crate) fn raise(&self, own: Option<u16>) {
        if let Some(index) = self.0.as_ref().and_then(|kept| kept.index).or(own) {
            set_index(index);
        }
    }

    /// Whether the look for the keyboard shows where the keyboard is. A ring does it otherwise.
    pub(crate) fn marks_focus(&self) -> bool {
        self.0.as_ref().is_some_and(|kept| kept.marks_focus)
    }

    /// The colours of the sides to draw with, which are those of `more` where no look counts.
    #[inline]
    pub(crate) fn boxes<'a>(
        &'a self,
        more: Option<&'a crate::style::More>,
    ) -> Option<&'a boxes::More> {
        self.0
            .as_ref()
            .and_then(|kept| kept.applied.as_ref())
            .map(|(_, boxes)| boxes)
            .or(more.map(|more| &more.boxes))
    }

    /// Runs `f`, the layout or prepaint of what is in the box. What moves in it goes along with
    /// the text of the box.
    #[inline]
    pub(crate) fn around<R>(&self, f: impl FnOnce() -> R) -> R {
        match &self.0 {
            Some(kept) if kept.text_moves => while_text_moves(f),
            _ => f(),
        }
    }

    /// The style to draw with.
    #[inline]
    pub(crate) fn style<'a>(&'a self, base: &'a StyleRefinement) -> &'a StyleRefinement {
        self.0
            .as_ref()
            .and_then(|kept| kept.applied.as_ref())
            .map_or(base, |(style, _)| style)
    }

    /// Follows the pointer, if there is anything to show. Call it while painting.
    #[inline]
    pub(crate) fn follow(&self, at: &Pointed, window: &mut Window, cx: &App) {
        if let Some(tracker) = self.0.as_ref().and_then(|kept| kept.tracker.as_ref()) {
            tracker.follow(at, window, cx);
        }
    }
}
