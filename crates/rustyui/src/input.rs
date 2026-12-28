//! What the pointer and the keys did last in each window. GPUI keeps the last place of a pointer
//! that left the window, and counts a move of the mouse as the end of using the keyboard.

use gpui::{
    App, DispatchPhase, Global, MouseDownEvent, MouseExitEvent, MouseMoveEvent, ScrollEvent,
    Window, WindowId,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};

/// What a window heard last.
#[derive(Clone, Copy, Default)]
pub(crate) struct Input {
    /// A key was used, and nothing was pressed with the pointer after it.
    keys: bool,
    /// The pointer left the window.
    outside: bool,
    /// Changes each time the pointer does something.
    pub(crate) turn: u32,
}

#[derive(Default)]
struct Inputs(RefCell<HashMap<WindowId, Input>>);

impl Global for Inputs {}

thread_local! {
    /// Whether the pointer is in the window that is being drawn.
    static INSIDE: Cell<bool> = const { Cell::new(true) };
}

impl Input {
    pub(crate) fn of(window: &Window, cx: &App) -> Self {
        let inputs = cx.global::<Inputs>().0.borrow();
        let input = inputs.get(&window.window_handle().window_id());
        input.copied().unwrap_or_default()
    }

    /// Whether something can be under the pointer: it is in the window, and it is not a finger.
    pub(crate) fn points(self, window: &Window) -> bool {
        !self.outside && !window.last_input_was_touch()
    }
}

/// Call it when the drawing of a window starts, for [`inside`].
pub(crate) fn start_drawing(window: &Window, cx: &App) {
    INSIDE.set(!Input::of(window, cx).outside);
}

/// Whether GPUI can be asked for a hover style in this drawing: it knows about a finger, but it
/// keeps the style of what was under a pointer that left the window.
pub(crate) fn inside() -> bool {
    INSIDE.get()
}

fn change(window: &Window, cx: &App, change: impl FnOnce(&mut Input)) {
    let mut inputs = cx.global::<Inputs>().0.borrow_mut();
    let input = inputs.entry(window.window_handle().window_id());
    change(input.or_default());
}

/// Whether the control with the keyboard shows that it has it. As in a browser, that starts with a
/// key and ends with a press, and not with the next move of the mouse.
pub(crate) fn shows_focus(window: &Window, cx: &App) -> bool {
    window.last_input_was_keyboard() || Input::of(window, cx).keys
}

pub(crate) fn set_up(cx: &mut App) {
    cx.set_global(Inputs::default());
    cx.on_window_closed(|cx, window| {
        cx.global::<Inputs>().0.borrow_mut().remove(&window);
    })
    .detach();
}

/// Call it for each key. A modifier alone is not one that uses the keyboard.
pub(crate) fn hear_key(window: &Window, cx: &App) {
    if window.last_input_was_keyboard() {
        change(window, cx, |input| input.keys = true);
    }
}

/// Listens for the pointer. Call it while painting, before anything else that listens.
pub(crate) fn hear_pointer(window: &mut Window) {
    fn back(phase: DispatchPhase, window: &mut Window, cx: &App) {
        if phase.capture() {
            let mut came = false;
            change(window, cx, |input| {
                came = std::mem::take(&mut input.outside);
                input.turn = input.turn.wrapping_add(1);
            });
            // The tint of a control is only there while the pointer is.
            if came {
                window.refresh();
            }
        }
    }
    window.on_mouse_event(|_: &MouseMoveEvent, phase, window, cx| back(phase, window, cx));
    window.on_mouse_event(|_: &ScrollEvent, phase, window, cx| back(phase, window, cx));
    window.on_mouse_event(|_: &MouseDownEvent, phase, window, cx| {
        back(phase, window, cx);
        if phase.capture() && Input::of(window, cx).keys {
            change(window, cx, |input| input.keys = false);
            window.refresh();
        }
    });
    window.on_mouse_event(|_: &MouseExitEvent, phase, window, cx| {
        if phase.capture() {
            change(window, cx, |input| input.outside = true);
            window.refresh();
        }
    });
}
