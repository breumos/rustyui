//! A labelled button keeps an unmodified Enter for itself, so a dialog around it does not confirm
//! too. Seen from above: after Enter has gone up through every listener, `default_prevented` tells
//! whether the button claimed it, which is what a host above it reads.

use gpui::{Keystroke, Modifiers};
use rustyui::{prelude::*, testing};
use std::{cell::RefCell, rc::Rc};

static OFF: Atom<bool> = atom(|| false);
static NAME: Atom<String> = atom(String::new);

#[widget]
fn screen() -> impl View {
    column((button("Go").disabled(OFF.get()), text_field("Name", &NAME)))
}

fn key(name: &'static str) -> Keystroke {
    Keystroke::parse(name).expect("a key")
}

/// Opens the screen and records, for each Enter, whether it was prevented by the time it was done.
fn open() -> (testing::TestApp, Rc<RefCell<Vec<bool>>>) {
    let mut app = testing::open(screen);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let record = seen.clone();
    app.context().update(|_, cx| {
        cx.observe_keystrokes(move |event, window, _| {
            if event.keystroke.key == "enter" {
                record.borrow_mut().push(window.default_prevented());
            }
        })
        .detach();
    });
    (app, seen)
}

#[test]
fn a_focused_button_keeps_enter_when_it_comes_with_no_drawing_between() {
    let (mut app, seen) = open();
    app.context().update(|window, cx| {
        window.dispatch_keystroke(key("tab"), cx);
        window.dispatch_keystroke(key("enter"), cx);
    });
    assert_eq!(app.focused_name().as_deref(), Some("Go"));
    assert_eq!(*seen.borrow(), [true], "Enter went up unclaimed");
}

#[test]
fn enter_on_another_control_is_not_claimed_by_the_button() {
    let (mut app, seen) = open();
    app.context().update(|window, cx| {
        window.dispatch_keystroke(key("tab"), cx);
        window.dispatch_keystroke(key("tab"), cx);
        window.dispatch_keystroke(key("enter"), cx);
    });
    assert_eq!(app.focused_name().as_deref(), Some("Name"));
    assert_eq!(
        *seen.borrow(),
        [false],
        "the button claimed Enter of another control"
    );
}

#[test]
fn a_disabled_button_that_keeps_the_focus_does_not_claim_enter() {
    let (mut app, seen) = open();
    app.press("tab");
    app.change(|| OFF.set(true));
    assert_eq!(app.focused_name().as_deref(), Some("Go"));
    app.context()
        .update(|window, cx| window.dispatch_keystroke(key("enter"), cx));
    assert_eq!(*seen.borrow(), [false], "a disabled button claimed Enter");
}

#[test]
fn a_button_that_is_enabled_again_while_focused_claims_enter() {
    let (mut app, seen) = open();
    app.press("tab");
    app.change(|| OFF.set(true));
    app.change(|| OFF.set(false));
    app.context()
        .update(|window, cx| window.dispatch_keystroke(key("enter"), cx));
    assert_eq!(app.focused_name().as_deref(), Some("Go"));
    assert_eq!(*seen.borrow(), [true], "Enter went up unclaimed");
}

#[test]
fn a_button_focused_with_the_mouse_claims_enter() {
    let (mut app, seen) = open();
    let position = app.bounds("Go").center();
    app.context().simulate_click(position, Modifiers::none());
    app.context()
        .update(|window, cx| window.dispatch_keystroke(key("enter"), cx));
    assert_eq!(app.focused_name().as_deref(), Some("Go"));
    assert_eq!(*seen.borrow(), [true], "Enter went up unclaimed");
}
