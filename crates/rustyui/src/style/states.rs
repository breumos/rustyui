//! How a widget looks while something is so: under the pointer, pressed, with the keyboard, or
//! while the pointer is over a group it is in.
//!
//! [`applying`] is the one step that says which looks count now. A transition that moves between
//! looks starts from what it gives.

use super::{
    Look, Style, boxes, layout,
    motion::{Keyframes, Motion, Moves, Moving, Values, while_text_moves},
    values::Ramp,
};
use crate::{
    input::Input,
    mount::{Spot, id_at},
    order::set_index,
};
use gpui::{
    A11ySubtreeBuilder, App, Bounds, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior,
    HitboxId, InspectorElementId, InteractiveElement, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, Role, StyleRefinement,
    Styled, Window, accesskit,
};
use std::{cell::Cell, cell::RefCell, rc::Rc};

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
    pub(crate) id: std::cell::OnceCell<Box<gpui::ElementId>>,
}

impl More {
    /// The id of a box at `spot`, if it keeps something from one drawing to the next.
    pub(crate) fn id_at(&self, spot: Option<Spot>, name: &'static str) -> Option<gpui::ElementId> {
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
        self::transition(&mut only, transition);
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
    fn ramp_of(&self, now: Now) -> Option<Ramp> {
        let of = |look: &Look| look.data().rare()?.states.ramp.as_deref().copied();
        let own = self.ramp.as_deref().copied();
        self.looks(now).rev().find_map(of).or(own)
    }

    /// The index in the last look that has one now.
    fn index(&self, now: Now) -> Option<u16> {
        self.looks(now).rev().find_map(|look| look.data().index())
    }

    /// Whether nothing is set.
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
fn applying(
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
fn marks_focus(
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

/// What the pointer did to a widget, kept from one drawing to the next.
#[derive(Clone, Default)]
pub(crate) struct Tracker(Rc<Cell<Pointer>>);

#[derive(Clone, Copy, Default)]
struct Pointer {
    now: Now,
    /// The [`turn`](Input::turn) of the pointer that this counts for.
    turn: u32,
    /// How many times the widget, and the group it is in, went from under the pointer since it last
    /// did something.
    losses: [u8; 2],
}

/// The pointer comes back to a widget by itself while it lost it fewer times than this.
const LOSSES: u8 = 2;

impl Tracker {
    /// The tracker of the element `id`.
    pub(crate) fn of(id: &GlobalElementId, window: &mut Window) -> Self {
        window.with_element_state(id, |held: Option<Self>, _| {
            let held = held.unwrap_or_default();
            (held.clone(), held)
        })
    }

    /// What is so now. While keys are in use nothing is under the pointer, as in GPUI, and a
    /// finger is not over anything.
    pub(crate) fn now(&self, window: &Window) -> Now {
        let seen = self.0.get().now;
        if window.last_input_was_keyboard() || window.last_input_was_touch() {
            return Now {
                hovered: false,
                group_hovered: false,
                ..seen
            };
        }
        seen
    }

    /// Changes what is so, and says whether it was not so before.
    fn change(&self, change: impl FnOnce(&mut Now)) -> bool {
        let mut pointer = self.0.get();
        let before = pointer.now;
        change(&mut pointer.now);
        self.0.set(pointer);
        pointer.now != before
    }

    /// What is under a pointer that did not move changed: a layer came or went, or something moved.
    /// It can go and come back once, as when a toast passes. After that it does not come back by
    /// itself, or a look that takes the pointer from its own widget would go on and off without an
    /// end.
    fn catch_up(&self, live: [bool; 2], turn: u32) {
        let mut pointer = self.0.get();
        if pointer.turn != turn {
            (pointer.turn, pointer.losses) = (turn, [0; 2]);
        }
        let now = &mut pointer.now;
        let was = [&mut now.hovered, &mut now.group_hovered];
        for ((was, live), losses) in was.into_iter().zip(live).zip(&mut pointer.losses) {
            if *was && !live {
                *losses = losses.saturating_add(1);
            }
            *was = live && (*was || *losses < LOSSES);
        }
        self.0.set(pointer);
    }

    /// Follows the pointer for the drawing after this, and draws again when it changes what shows.
    /// Call it while painting.
    pub(crate) fn follow(&self, at: &Pointed, window: &mut Window, cx: &App) {
        let (own, group) = (at.hitbox().map(|it| it.id), at.group());
        let under = move |window: &Window, cx: &App| {
            let points = !cx.has_active_drag() && Input::of(window, cx).points(window);
            [own, group].map(|id| points && id.is_some_and(|id| id.is_hovered(window)))
        };
        if !window.last_input_was_keyboard() {
            let shown = self.now(window);
            self.catch_up(under(window, cx), Input::of(window, cx).turn);
            if self.now(window) != shown {
                window.on_next_frame(|window, _| window.refresh());
            }
        }
        let held = self.clone();
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx: &mut App| {
            let [hovered, group_hovered] = under(window, cx);
            let moved = |now: &mut Now| {
                (now.hovered, now.group_hovered) = (hovered, group_hovered);
            };
            if phase.bubble() && held.change(moved) {
                window.refresh();
            }
        });
        let held = self.clone();
        window.on_mouse_event(move |_: &MouseExitEvent, _, window, _: &mut App| {
            let left = |now: &mut Now| (now.hovered, now.group_hovered) = (false, false);
            if held.change(left) {
                window.refresh();
            }
        });
        let held = self.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _: &mut App| {
            // Before what is inside, which may keep the press for itself.
            if !phase.capture() || event.button != MouseButton::Left {
                return;
            }
            let [pressed, group_pressed] =
                [own, group].map(|id| id.is_some_and(|id| id.is_hovered(window)));
            let down = |now: &mut Now| {
                (now.pressed, now.group_pressed) = (pressed, group_pressed);
            };
            if held.change(down) {
                window.refresh();
            }
        });
        let held = self.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _: &mut App| {
            let up = |now: &mut Now| (now.pressed, now.group_pressed) = (false, false);
            if phase.capture() && held.change(up) {
                window.refresh();
            }
        });
    }
}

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
        more: Option<&super::More>,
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
    pub(crate) fn boxes<'a>(&'a self, more: Option<&'a super::More>) -> Option<&'a boxes::More> {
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

/// Whether the box needs an id to keep something from one drawing to the next.
pub(crate) fn needs_id(more: Option<&More>) -> bool {
    more.is_some_and(More::keeps)
}

/// The id of a box that is at `spot`, if there is one.
pub(crate) fn id_of(spot: Option<Spot>, name: &'static str) -> gpui::ElementId {
    spot.map_or_else(|| name.into(), |spot| id_at(spot, &name))
}

thread_local! {
    /// The groups around what is being prepainted, the nearest last.
    static GROUPS: RefCell<Vec<Group>> = const { RefCell::new(Vec::new()) };
}

/// Where the pointer is over a group. Known once all that is in the group is prepainted.
type Group = Rc<Cell<Option<HitboxId>>>;

/// Where the pointer can be over a box, and the group it is in. One word, as the hitbox it was.
#[derive(Default)]
pub(crate) struct Pointed(Option<Box<Place>>);

struct Place {
    hitbox: Option<Hitbox>,
    group: Option<Group>,
}

impl Pointed {
    /// Runs `f`, the prepaint of what is in a box, and makes room for the pointer over `bounds` if
    /// the box needs it or `other` says so. That is on top of what is in the box, so a layer in
    /// there does not keep the pointer from the box. One that comes later does.
    #[inline]
    pub(crate) fn over<R>(
        more: Option<&More>,
        other: bool,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        f: impl FnOnce(&mut Window) -> R,
    ) -> (Self, R) {
        if let Some(more) = more {
            return Self::watched(more, other, bounds, window, f);
        }
        let result = f(window);
        let place = other.then(|| {
            Box::new(Place {
                hitbox: Some(window.insert_hitbox(bounds, HitboxBehavior::Normal)),
                group: None,
            })
        });
        (Self(place), result)
    }

    fn watched<R>(
        more: &More,
        other: bool,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        f: impl FnOnce(&mut Window) -> R,
    ) -> (Self, R) {
        let in_group = more.group_hover.is_some() || more.group_active.is_some();
        let around = || GROUPS.with_borrow(|groups| groups.last().cloned());
        let group = in_group.then(around).flatten();
        let own = more.group.then(Group::default);
        if let Some(own) = &own {
            GROUPS.with_borrow_mut(|groups| groups.push(own.clone()));
        }
        let result = f(window);
        if own.is_some() {
            GROUPS.with_borrow_mut(|groups| groups.pop());
        }
        let wants = other || more.pointed();
        let hitbox = wants.then(|| window.insert_hitbox(bounds, HitboxBehavior::Normal));
        if let Some(own) = own {
            own.set(hitbox.as_ref().map(|hitbox| hitbox.id));
        }
        let needed = hitbox.is_some() || group.is_some();
        let place = needed.then(|| Box::new(Place { hitbox, group }));
        (Self(place), result)
    }

    /// The group around the box, if there is one that it needs.
    fn group(&self) -> Option<HitboxId> {
        self.0.as_ref()?.group.as_ref()?.get()
    }

    /// The place of the pointer, if the box has one.
    #[inline]
    pub(crate) fn hitbox(&self) -> Option<&Hitbox> {
        self.0.as_ref().and_then(|place| place.hitbox.as_ref())
    }
}

/// Writes `style` to the look in `slot`.
pub(crate) fn refine(slot: &mut Option<Look>, style: impl FnOnce(Look) -> Look) {
    *slot = Some(style(slot.take().unwrap_or_default()));
}

/// Writes the motion from one look to another to `more`.
pub(crate) fn transition(more: &mut More, motion: impl Into<Motion>) {
    more.moves.get_or_insert_default().transition = Some(motion.into());
}

/// Writes the keyframes to go through to `more`.
pub(crate) fn animate(more: &mut More, keyframes: Keyframes) {
    more.moves.get_or_insert_default().animation = Some(Rc::new(keyframes));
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
                $crate::style::states::transition(self.states.get_or_insert_default(), motion);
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
                $crate::style::states::animate(self.states.get_or_insert_default(), keyframes);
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

/// An element of GPUI with the looks that show at times: a scroll, a list, a picture. A box of
/// RustyUI does the same inside [`Frame`](crate::widgets). Without such looks it is not made.
pub(crate) struct Stated<E> {
    inner: E,
    states: Box<More>,
    base: Option<StyleRefinement>,
    /// Is the one of `inner`, or this one, which is made only for an `inner` that has none.
    id: ElementId,
    own_id: bool,
    /// Where the padding goes, when it is not for `inner` itself.
    room: Option<Room>,
}

/// The padding, the gap and the alignment of a box, for a box in it to use instead. Written while
/// the outer box is laid out, before the inner one.
pub(crate) type Room = Rc<Cell<StyleRefinement>>;

/// Moves what is for a [`Room`] out of `style`.
fn make_room(style: &mut StyleRefinement, room: &Room) {
    room.set(StyleRefinement {
        padding: std::mem::take(&mut style.padding),
        gap: std::mem::take(&mut style.gap),
        align_items: style.align_items.take(),
        ..StyleRefinement::default()
    });
}

impl<E: Element + InteractiveElement> Stated<E> {
    /// Gives `inner` the looks of `states`, if it has any that show at times, or motion.
    pub(crate) fn of(inner: E, states: Option<&More>) -> AnyElementOr<E> {
        let Some(states) = states.filter(|it| it.keeps()) else {
            return AnyElementOr::Plain(inner);
        };
        let (id, own_id) = match Element::id(&inner) {
            Some(id) => (id, false),
            None => ("states".into(), true),
        };
        AnyElementOr::Stated(Box::new(Self {
            inner,
            states: Box::new(states.clone()),
            base: None,
            id,
            own_id,
            room: None,
        }))
    }

    /// The same for a box that gives its padding, as it is now, to one in it.
    pub(crate) fn around(mut inner: E, states: Option<&More>, room: Room) -> AnyElementOr<E> {
        if states.is_none_or(|it| !it.keeps()) {
            make_room(&mut inner.interactivity().base_style, &room);
        }
        let mut element = Self::of(inner, states);
        if let AnyElementOr::Stated(stated) = &mut element {
            stated.room = Some(room);
        }
        element
    }
}

/// What [`Stated::of`] gives: the element as it was, or with looks.
pub(crate) enum AnyElementOr<E> {
    Plain(E),
    Stated(Box<Stated<E>>),
}

impl<E: Element + InteractiveElement + 'static> IntoElement for AnyElementOr<E> {
    type Element = gpui::AnyElement;

    fn into_element(self) -> gpui::AnyElement {
        match self {
            Self::Plain(inner) => inner.into_any_element(),
            Self::Stated(stated) => (*stated).into_any_element(),
        }
    }
}

impl<E: Element + InteractiveElement> Element for Stated<E> {
    type RequestLayoutState = (E::RequestLayoutState, Looks);
    type PrepaintState = (E::PrepaintState, Pointed);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut looks = Looks::default();
        if let Some(id) = id {
            let base = self
                .base
                .get_or_insert_with(|| (*self.inner.interactivity().base_style).clone());
            looks = Looks::of_native(base, &self.states, id, false, window, cx);
            let mut style = looks.style(base).clone();
            if let Some(room) = &self.room {
                make_room(&mut style, room);
            }
            *self.inner.interactivity().base_style = style;
        }
        // An element without an id of its own stays without one.
        let given = if self.own_id { None } else { id };
        let inner = &mut self.inner;
        let (layout, state) = looks.around(|| inner.request_layout(given, inspector, window, cx));
        looks.raise(None);
        (layout, (state, looks))
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (layout, looks): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let inner = &mut self.inner;
        let given = if self.own_id { None } else { id };
        // A list lays out its rows only now.
        let (pointed, state) = Pointed::over(Some(&self.states), false, bounds, window, |window| {
            looks.around(|| inner.prepaint(given, inspector, bounds, layout, window, cx))
        });
        (state, pointed)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (layout, looks): &mut Self::RequestLayoutState,
        (prepaint, pointed): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        looks.follow(pointed, window, cx);
        let given = if self.own_id { None } else { id };
        self.inner
            .paint(given, inspector, bounds, layout, prepaint, window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        (prepaint, _): &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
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
