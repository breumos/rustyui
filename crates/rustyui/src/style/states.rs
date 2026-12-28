//! How a widget looks while something is so: under the pointer, pressed, with the keyboard, or
//! while the pointer is over a group it is in.
//!
//! [`applying`] is the one step that says which looks count now. A transition that moves between
//! looks starts from what it gives.

use super::{
    Look, Style, boxes,
    motion::{Keyframes, Motion, Moves, Moving, Values, while_text_moves},
    values::Ramp,
};
use crate::mount::{Spot, id_at};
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

    /// Only the motion, for a box that takes none of the looks.
    pub(crate) fn motion(self) -> Self {
        Self {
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

/// The style of a widget now: `base` with the looks that count over it, or `None` when none does.
/// Later ones win: focus, the group under the pointer, the widget under the pointer, the group
/// pressed, the widget pressed.
pub(crate) fn applying(more: &More, now: Now, base: &StyleRefinement) -> Option<StyleRefinement> {
    let mut applied: Option<StyleRefinement> = None;
    for look in more.looks(now) {
        let style = applied.get_or_insert_with(|| base.clone());
        gpui::Refineable::refine(style, &look.data().base);
    }
    applied
}

/// What the pointer did to a widget, kept from one drawing to the next.
#[derive(Clone, Default)]
pub(crate) struct Tracker(Rc<Cell<Now>>);

impl Tracker {
    /// The tracker of the element `id`.
    pub(crate) fn of(id: &GlobalElementId, window: &mut Window) -> Self {
        window.with_element_state(id, |held: Option<Self>, _| {
            let held = held.unwrap_or_default();
            (held.clone(), held)
        })
    }

    /// What is so now. While keys are in use nothing is under the pointer, as in GPUI.
    pub(crate) fn now(&self, window: &Window) -> Now {
        let seen = self.0.get();
        if window.last_input_was_keyboard() {
            return Now {
                hovered: false,
                group_hovered: false,
                ..seen
            };
        }
        seen
    }

    /// Follows the pointer for the drawing after this, and draws again when it changes what shows.
    /// Call it while painting.
    pub(crate) fn follow(&self, at: &Pointed, window: &mut Window, cx: &App) {
        let (own, group) = (at.hitbox().map(|it| it.id), at.group());
        let under = move |id: Option<HitboxId>, window: &Window, cx: &App| {
            !cx.has_active_drag() && id.is_some_and(|id| id.is_hovered(window))
        };
        // A layer that came or went over a pointer that did not move.
        let seen = self.0.get();
        let live = Now {
            hovered: under(own, window, cx),
            group_hovered: under(group, window, cx),
            ..seen
        };
        if live != seen && !window.last_input_was_keyboard() {
            self.0.set(live);
            window.on_next_frame(|window, _| window.refresh());
        }
        let held = self.0.clone();
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx: &mut App| {
            let seen = held.get();
            let now = Now {
                hovered: under(own, window, cx),
                group_hovered: under(group, window, cx),
                ..seen
            };
            if phase.bubble() && now != seen {
                held.set(now);
                window.refresh();
            }
        });
        let held = self.0.clone();
        window.on_mouse_event(move |_: &MouseExitEvent, _, window, _: &mut App| {
            let seen = held.get();
            if seen.hovered || seen.group_hovered {
                held.set(Now {
                    hovered: false,
                    group_hovered: false,
                    ..seen
                });
                window.refresh();
            }
        });
        let held = self.0.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _: &mut App| {
            // Before what is inside, which may keep the press for itself.
            if !phase.capture() || event.button != MouseButton::Left {
                return;
            }
            let seen = held.get();
            let now = Now {
                pressed: own.is_some_and(|id| id.is_hovered(window)),
                group_pressed: group.is_some_and(|id| id.is_hovered(window)),
                ..seen
            };
            if now != seen {
                held.set(now);
                window.refresh();
            }
        });
        let held = self.0.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _: &mut App| {
            let seen = held.get();
            if phase.capture() && (seen.pressed || seen.group_pressed) {
                held.set(Now {
                    pressed: false,
                    group_pressed: false,
                    ..seen
                });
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
    applied: Option<StyleRefinement>,
    /// What a box that moves has besides `applied`, and whether the text in it moves.
    moved: Option<(boxes::More, bool)>,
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
        now.focus_visible = focus_visible;
        let mut applied = applying(more, now, base);
        let moved = more.moves.as_deref().map(|moves| {
            let target = Values {
                style: applied.take().unwrap_or_else(|| base.clone()),
                boxes: boxes.cloned().unwrap_or_default(),
                ramp: more.ramp_of(now),
            };
            let moving = Moving::of(id, window);
            let (shown, text) = moving.borrow_mut().step(moves, target, window, cx);
            applied = Some(shown.style);
            (shown.boxes, text)
        });
        Self(Some(Box::new(Kept {
            applied,
            moved,
            tracker,
        })))
    }

    /// The colours of the sides to draw with, which are those of `more` where nothing moves.
    #[inline]
    pub(crate) fn boxes<'a>(&'a self, more: Option<&'a super::More>) -> Option<&'a boxes::More> {
        self.0
            .as_ref()
            .and_then(|kept| kept.moved.as_ref())
            .map(|(boxes, _)| boxes)
            .or(more.map(|more| &more.boxes))
    }

    /// Runs `f`, the layout or prepaint of what is in the box. What moves in it goes along with
    /// the text of the box.
    #[inline]
    pub(crate) fn around<R>(&self, f: impl FnOnce() -> R) -> R {
        match &self.0 {
            Some(kept) if kept.moved.as_ref().is_some_and(|(_, text)| *text) => while_text_moves(f),
            _ => f(),
        }
    }

    /// The style to draw with.
    #[inline]
    pub(crate) fn style<'a>(&'a self, base: &'a StyleRefinement) -> &'a StyleRefinement {
        self.0
            .as_ref()
            .and_then(|kept| kept.applied.as_ref())
            .unwrap_or(base)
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
    static GROUPS: RefCell<Vec<HitboxId>> = const { RefCell::new(Vec::new()) };
}

/// Where the pointer can be over a box, and the group it is in. One word, as the hitbox it was.
#[derive(Default)]
pub(crate) struct Pointed(Option<Box<Place>>);

struct Place {
    hitbox: Option<Hitbox>,
    group: Option<HitboxId>,
    is_group: bool,
}

impl Pointed {
    /// Makes room for the pointer over `bounds`, if the box needs it or `other` says so. Call it
    /// in prepaint, before what is in the box: that is on top of it.
    #[inline]
    pub(crate) fn insert(
        more: Option<&More>,
        other: bool,
        bounds: Bounds<Pixels>,
        window: &mut Window,
    ) -> Self {
        match more {
            Some(more) => Self::placed(more, other, bounds, window),
            None if other => Self(Some(Box::new(Place {
                hitbox: Some(window.insert_hitbox(bounds, HitboxBehavior::Normal)),
                group: None,
                is_group: false,
            }))),
            None => Self(None),
        }
    }

    fn placed(more: &More, other: bool, bounds: Bounds<Pixels>, window: &mut Window) -> Self {
        let wants = other || more.pointed();
        let in_group = more.group_hover.is_some() || more.group_active.is_some();
        if !wants && !in_group {
            return Self(None);
        }
        let hitbox = wants.then(|| window.insert_hitbox(bounds, HitboxBehavior::Normal));
        let is_group = more.group && hitbox.is_some();
        let group = match &hitbox {
            Some(own) if is_group => Some(own.id),
            _ if in_group => GROUPS.with_borrow(|groups| groups.last().copied()),
            _ => None,
        };
        Self(Some(Box::new(Place {
            hitbox,
            group,
            is_group,
        })))
    }

    /// The group the box is in or is, if there is one.
    fn group(&self) -> Option<HitboxId> {
        self.0.as_ref().and_then(|place| place.group)
    }

    /// The place of the pointer, if the box has one.
    #[inline]
    pub(crate) fn hitbox(&self) -> Option<&Hitbox> {
        self.0.as_ref().and_then(|place| place.hitbox.as_ref())
    }

    /// Runs `f`, the prepaint of what is in the box, which is in this group if the box is one.
    #[inline]
    pub(crate) fn around<R>(&self, f: impl FnOnce() -> R) -> R {
        let Some(id) = self
            .0
            .as_ref()
            .filter(|place| place.is_group)
            .and_then(|place| place.hitbox.as_ref())
            .map(|hitbox| hitbox.id)
        else {
            return f();
        };
        GROUPS.with_borrow_mut(|groups| groups.push(id));
        let result = f();
        GROUPS.with_borrow_mut(|groups| groups.pop());
        result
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
    /// [`group`](Self::group). Without a group around, it never shows.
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

            /// How it looks while the keyboard is on it. This replaces the ring that shows there.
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
        }))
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
            *self.inner.interactivity().base_style = looks.style(base).clone();
        }
        // An element without an id of its own stays without one.
        let given = if self.own_id { None } else { id };
        let inner = &mut self.inner;
        let (layout, state) = looks.around(|| inner.request_layout(given, inspector, window, cx));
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
        // Before the hitboxes of the element, so that what it holds is on top.
        let pointed = Pointed::insert(Some(&self.states), false, bounds, window);
        let inner = &mut self.inner;
        let given = if self.own_id { None } else { id };
        // A list lays out its rows only now.
        let state = looks.around(|| {
            pointed.around(|| inner.prepaint(given, inspector, bounds, layout, window, cx))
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
