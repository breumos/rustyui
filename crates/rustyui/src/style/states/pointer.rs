//! What the pointer did to a widget, and where it can be over a box.

use super::more::{More, Now};
use crate::input::Input;
use gpui::{
    App, Bounds, GlobalElementId, Hitbox, HitboxBehavior, HitboxId, MouseButton, MouseDownEvent,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, Window,
};
use std::{cell::Cell, cell::RefCell, rc::Rc};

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
