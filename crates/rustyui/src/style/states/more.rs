//! The looks that only show at times, which of them count now, and what they make of a style.

use super::id_of;
use crate::{
    mount::Spot,
    style::{
        Look, Style, boxes, layout,
        motion::{self, Moves},
        values::Ramp,
    },
};
use gpui::{ElementId, StyleRefinement, Window};

/// The looks that only show at times.
#[derive(Clone, Default)]
#[doc(hidden)]
pub struct More {
    pub(crate) hover: Option<Look>,
    pub(crate) active: Option<Look>,
    pub(crate) focus_visible: Option<Look>,
    pub(crate) group_hover: Option<Look>,
    pub(crate) group_active: Option<Look>,
    /// Whether what is inside takes `group_hover` and `group_active` from this box.
    pub(crate) group: bool,
    /// How the box moves from one look to another.
    pub(crate) moves: Option<Box<Moves>>,
    /// The parts of the background set beside these looks, if it is a gradient.
    pub(crate) ramp: Option<Box<Ramp>>,
    /// Found when it is first needed, for a box that keeps what the pointer did or how it moves.
    pub(crate) id: std::cell::OnceCell<Box<ElementId>>,
}

impl More {
    /// The id of a box at `spot`, if it keeps something from one drawing to the next.
    pub(crate) fn id_at(&self, spot: Option<Spot>, name: &'static str) -> Option<ElementId> {
        self.keeps()
            .then(|| (**self.id.get_or_init(|| Box::new(id_of(spot, name)))).clone())
    }

    pub(crate) fn add(&mut self, later: Self) {
        for (mine, later) in [
            (&mut self.hover, later.hover),
            (&mut self.active, later.active),
            (&mut self.focus_visible, later.focus_visible),
            (&mut self.group_hover, later.group_hover),
            (&mut self.group_active, later.group_active),
        ] {
            if let Some(later) = later {
                *mine = Some(mine.take().unwrap_or_default().look(later));
            }
        }
        self.group |= later.group;
        if let Some(later) = later.moves {
            self.moves.get_or_insert_default().add(*later);
        }
        self.ramp = later.ramp.or(self.ramp.take());
    }

    /// Only the motion from one look to another, for what moves along with the box.
    pub(crate) fn transition(&self) -> Option<Self> {
        let transition = self.moves.as_ref()?.transition?;
        let mut only = Self::default();
        motion::transition(&mut only.moves, transition);
        Some(only)
    }

    /// Only the motion, for a box that takes none of the looks. What is in it still has its group.
    pub(crate) fn motion(self) -> Self {
        Self {
            group: self.group,
            moves: self.moves,
            ramp: self.ramp,
            ..Self::default()
        }
    }

    /// The looks that count now, the later ones over the others.
    fn looks(&self, now: Now) -> impl DoubleEndedIterator<Item = &Look> {
        [
            (now.focus_visible, &self.focus_visible),
            (now.group_hovered, &self.group_hover),
            (now.hovered, &self.hover),
            (now.group_pressed, &self.group_active),
            (now.pressed, &self.active),
        ]
        .into_iter()
        .filter_map(|(on, look)| look.as_ref().filter(|_| on))
    }

    /// The parts of the last gradient that is set now.
    pub(super) fn ramp_of(&self, now: Now) -> Option<Ramp> {
        let of = |look: &Look| look.data().rare()?.states.ramp.as_deref().copied();
        let own = self.ramp.as_deref().copied();
        self.looks(now).rev().find_map(of).or(own)
    }

    /// The index in the last look that has one now.
    pub(super) fn index(&self, now: Now) -> Option<u16> {
        self.looks(now).rev().find_map(|look| look.data().index())
    }

    pub(crate) fn is_empty(&self) -> bool {
        !self.keeps() && self.focus_visible.is_none() && !self.group
    }

    /// Whether the pointer decides how the box looks.
    pub(crate) fn watches(&self) -> bool {
        self.hover.is_some()
            || self.active.is_some()
            || self.group_hover.is_some()
            || self.group_active.is_some()
    }

    /// Whether the box keeps something from one drawing to the next.
    pub(crate) fn keeps(&self) -> bool {
        self.watches() || self.moves.is_some()
    }

    /// Whether the box needs a place of its own that the pointer can be over.
    pub(crate) fn pointed(&self) -> bool {
        self.hover.is_some() || self.active.is_some() || self.group
    }
}

/// What is so about a widget at the moment.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Now {
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    pub(crate) group_hovered: bool,
    pub(crate) group_pressed: bool,
    pub(crate) focus_visible: bool,
}

/// The style of a widget now and the colours of its sides: `base` and `boxes` with the looks that
/// count over them, or `None` when none does. Later ones win: focus, the group under the pointer,
/// the widget under the pointer, the group pressed, the widget pressed.
pub(super) fn applying(
    more: &More,
    now: Now,
    base: &StyleRefinement,
    boxes: Option<&boxes::More>,
) -> Option<(StyleRefinement, boxes::More)> {
    let mut applied: Option<(StyleRefinement, boxes::More)> = None;
    for look in more.looks(now) {
        let (style, boxes) =
            applied.get_or_insert_with(|| (base.clone(), boxes.cloned().unwrap_or_default()));
        let look = look.data();
        boxes.add(look.rare().map(|more| &more.boxes), &look.base);
        layout::lay_over(style, &look.base);
    }
    if let Some((style, boxes)) = &mut applied {
        boxes.settle(style);
    }
    applied
}

/// The same style for all that look the same: what cannot be seen is gone, and what is not set is
/// as if it was set to what shows without it.
fn seen(
    (mut style, mut boxes): (StyleRefinement, boxes::More),
    window: &Window,
) -> (StyleRefinement, boxes::More) {
    let around = window.text_style();
    style.mouse_cursor = None;
    style.opacity.get_or_insert(1.);
    style
        .background
        .get_or_insert(gpui::transparent_black().into());
    style.box_shadow.get_or_insert_default();
    style.text.color.get_or_insert(around.color);
    style.text.font_size.get_or_insert(around.font_size);
    let widths = &mut style.border_widths;
    let mut line = false;
    let sides = [
        &mut widths.top,
        &mut widths.right,
        &mut widths.bottom,
        &mut widths.left,
    ];
    for (width, color) in sides.into_iter().zip(&mut boxes.sides) {
        if width.get_or_insert(gpui::px(0.).into()).is_zero() {
            *color = None;
        } else {
            *color = color.or(style.border_color);
            line = true;
        }
    }
    style.border_color = style.border_color.filter(|_| line);
    (style, boxes)
}

/// Whether the look for the keyboard shows now, and changes something that can be seen in
/// `applied`, which has all looks.
pub(super) fn marks_focus(
    more: &More,
    now: Now,
    (base, boxes): (&StyleRefinement, Option<&boxes::More>),
    applied: &Option<(StyleRefinement, boxes::More)>,
    window: &Window,
) -> bool {
    now.focus_visible && {
        let without = Now {
            focus_visible: false,
            ..now
        };
        let look = |applied: Option<_>| {
            let own = || (base.clone(), boxes.cloned().unwrap_or_default());
            seen(applied.unwrap_or_else(own), window)
        };
        look(applying(more, without, base, boxes)) != look(applied.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BLACK, BoxStyle, Cursor, LayoutStyle, TRANSPARENT, WordStyle, testing};

    /// Bug (M7): a look for the keyboard that changes nothing that can be seen takes the ring away,
    /// and nothing shows where the keyboard is.
    #[test]
    fn only_a_look_that_can_be_seen_replaces_the_ring() {
        let mut app = testing::open(|| crate::text("Any"));
        let mut marks = |look: fn(Look) -> Look| {
            let more = More {
                focus_visible: Some(look(Look::default())),
                ..More::default()
            };
            let now = Now {
                focus_visible: true,
                ..Now::default()
            };
            let base = StyleRefinement::default();
            let applied = applying(&more, now, &base, None);
            app.context()
                .update(|window, _| marks_focus(&more, now, (&base, None), &applied, window))
        };
        assert!(!marks(|it| it));
        assert!(!marks(|it| it.cursor(Cursor::Pointer)));
        assert!(!marks(|it| it.border_color(BLACK)));
        assert!(!marks(|it| it.border_top(0, BLACK)));
        assert!(!marks(|it| it.background(TRANSPARENT).opacity(1)));
        assert!(marks(|it| it.border_top(2, BLACK)));
        assert!(marks(|it| it.background(BLACK)));
        assert!(marks(|it| it.color(0xff0000)));
        assert!(marks(|it| it.width(10)));
    }
}
