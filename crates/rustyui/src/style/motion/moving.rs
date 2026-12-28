//! What a widget with motion keeps from one drawing to the next.

use super::{
    Keyframes, Motion,
    ease::Step,
    slots::{SLOTS, Slot, TEXT_COLOR, TEXT_SIZE, Value, Values},
};
use gpui::{AbsoluteLength, App, GlobalElementId, Hsla, Task, Window};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/// One value that moves.
struct Track {
    slot: &'static Slot,
    from: Value,
    to: Value,
    /// What was drawn last.
    shown: Value,
    since: Instant,
    motion: Motion,
}

/// When the next drawing is due.
#[derive(Default)]
struct Due {
    now: bool,
    later: Option<Duration>,
}

impl Due {
    fn after(&mut self, step: &Step) {
        match *step {
            Step::Waits(time) => {
                self.later = Some(self.later.map_or(time, |other| other.min(time)));
            }
            Step::Moves(_) => self.now = true,
            Step::Ended => {}
        }
    }
}

thread_local! {
    /// Whether the text around what is laid out changed by a motion since the last drawing.
    static TEXT_MOVES: Cell<bool> = const { Cell::new(false) };
}

/// The motion of a widget.
#[derive(Clone, Default)]
pub(crate) struct Moves {
    pub(crate) transition: Option<Motion>,
    pub(crate) animation: Option<Rc<Keyframes>>,
}

impl Moves {
    pub(crate) fn add(&mut self, later: Self) {
        self.transition = later.transition.or(self.transition);
        self.animation = later.animation.or(self.animation.take());
    }
}

/// What a widget with motion keeps from one drawing to the next.
#[derive(Default)]
pub(crate) struct Moving {
    /// The look it had to move to in the last drawing, if it has a transition.
    target: Option<Values>,
    /// Whether the colour and the size of the text in it are those of the text around.
    inherits: [bool; 2],
    tracks: Vec<Track>,
    /// The keyframes it goes through, and since when.
    began: Option<(Rc<Keyframes>, Instant)>,
    /// The colour and the size of the text that was drawn last.
    text: Option<(Option<Hsla>, Option<AbsoluteLength>)>,
    /// Draws again when a delay is over.
    wake: Option<Task<()>>,
}

impl Moving {
    /// What the element `id` keeps.
    pub(crate) fn of(id: &GlobalElementId, window: &mut Window) -> Rc<RefCell<Self>> {
        window.with_element_state(id, |held: Option<Rc<RefCell<Self>>>, _| {
            let held = held.unwrap_or_default();
            (held.clone(), held)
        })
    }

    /// The values to draw with now for a widget that should look like `target`, and whether the
    /// text in it moves. Asks for the next drawing if there is more to come.
    pub(crate) fn step(
        &mut self,
        moves: &Moves,
        mut target: Values,
        window: &mut Window,
        cx: &App,
    ) -> (Values, bool) {
        let now = cx.background_executor().now();
        let still = cx.reduce_motion();
        let mut due = Due::default();

        // The text takes its colour and size from around the widget, and moves when they change.
        let around = window.text_style();
        let own = &mut target.style.text;
        let inherits = [own.color.is_none(), own.font_size.is_none()];
        own.color.get_or_insert(around.color);
        own.font_size.get_or_insert(around.font_size);
        let inherited = std::mem::replace(&mut self.inherits, inherits);
        if TEXT_MOVES.get()
            && let Some(before) = &mut self.target
        {
            // Around it they are on their way already. It goes along, and does not lag behind.
            for (at, slot) in [TEXT_COLOR, TEXT_SIZE].into_iter().enumerate() {
                let slot = &SLOTS[slot];
                if inherited[at]
                    && inherits[at]
                    && let Some(value) = slot.of(&target)
                {
                    for track in &mut self.tracks {
                        if std::ptr::eq(track.slot, slot) {
                            track.to = value.clone();
                        }
                    }
                    (slot.set)(before, value);
                }
            }
        }
        target.fill_sides();

        match moves.transition {
            Some(motion) => self.transit(motion, still, &mut target, now, &mut due),
            None => (self.target, self.tracks) = (None, Vec::new()),
        }
        match &moves.animation {
            Some(keyframes) => {
                let began = self
                    .began
                    .take()
                    .filter(|(before, _)| before.goes_as(keyframes))
                    .map_or(now, |(_, since)| since);
                self.began = Some((keyframes.clone(), began));
                let step = match keyframes.times {
                    _ if keyframes.frames.is_empty() => None,
                    None if still => None,
                    Some(_) if still => Some(Step::Ended),
                    _ => Some(keyframes.place(now.saturating_duration_since(began))),
                };
                if let Some(step) = step {
                    due.after(&step);
                    let place = match step {
                        Step::Waits(_) => 0.,
                        Step::Moves(place) => place,
                        Step::Ended => keyframes.end(),
                    };
                    target = keyframes.over(target, place);
                }
            }
            None => self.began = None,
        }

        let text = (target.style.text.color, target.style.text.font_size);
        let text_moves = self.text.replace(text).is_some_and(|before| before != text);
        self.ask(&due, window, cx);
        target.boxes.settle(&mut target.style);
        (target, text_moves)
    }

    /// Moves what changed since the last drawing, and gives `target` the values on the way.
    fn transit(
        &mut self,
        motion: Motion,
        still: bool,
        target: &mut Values,
        now: Instant,
        due: &mut Due,
    ) {
        if still {
            self.tracks.clear();
        } else if let Some(before) = &self.target
            && before != target
        {
            for slot in SLOTS {
                let (old, new) = (slot.of(before), slot.of(target));
                if old == new {
                    continue;
                }
                let on_the_way = self
                    .tracks
                    .iter()
                    .position(|track| std::ptr::eq(track.slot, slot))
                    .map(|at| self.tracks.swap_remove(at).shown);
                if let (Some(from), Some(to)) = (on_the_way.or(old), new)
                    && from != to
                    && from.toward(&to, 0.).is_some()
                {
                    self.tracks.push(Track {
                        slot,
                        shown: from.clone(),
                        from,
                        to,
                        since: now,
                        motion,
                    });
                }
            }
        }
        self.target = Some(target.clone());
        self.tracks.retain_mut(|track| {
            let step = track
                .motion
                .place(now.saturating_duration_since(track.since));
            due.after(&step);
            match step {
                Step::Waits(_) => {}
                Step::Moves(time) => {
                    let part = track.motion.ease.at(time);
                    if let Some(shown) = track.from.toward(&track.to, part) {
                        track.shown = shown;
                    }
                }
                Step::Ended => return false,
            }
            (track.slot.set)(target, track.shown.clone());
            true
        });
    }

    /// Asks for the next drawing: at once while something moves, and else when a delay is over.
    fn ask(&mut self, due: &Due, window: &mut Window, cx: &App) {
        self.wake = None;
        if due.now {
            window.request_animation_frame();
        } else if let Some(time) = due.later {
            let view = window.current_view();
            let timer = cx.background_executor().timer(time);
            self.wake = Some(window.spawn(cx, async move |cx| {
                timer.await;
                // The window can be closed by now, and then there is nothing to draw.
                cx.update(|_, cx| cx.notify(view)).ok();
            }));
        }
    }
}

/// Runs `f`, the layout or prepaint of what is in a widget whose text moves.
pub(crate) fn while_text_moves<R>(f: impl FnOnce() -> R) -> R {
    let before = TEXT_MOVES.replace(true);
    let result = f();
    TEXT_MOVES.set(before);
    result
}
