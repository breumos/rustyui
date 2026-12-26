//! Buttons and links.

use gpui::{InputEvent, KeyUpEvent, Keystroke, VisualContext};
use rustyui::{prelude::*, testing};

#[widget]
fn controls() -> impl View {
    let presses = use_state(0);
    let add = move || presses.update(|n| *n += 1);
    column((
        text(f!("Presses: {presses}")),
        button("Off").disabled(true).on_press(add),
        link("Off link", "https://example.com/off")
            .disabled(true)
            .on_press(add),
        link("Docs", "https://example.com/docs"),
        link("Here", "https://example.com/here").on_press(add),
    ))
}

#[test]
fn a_disabled_control_ignores_mouse_and_keyboard() {
    let mut app = testing::open(controls);
    app.click("Off");
    app.click("Off link");
    app.press("enter space");
    assert!(app.sees("Presses: 0"));
    app.press("tab");
    assert_eq!(app.focused().unwrap().to_string(), r#"Link "Docs" focused"#);
}

#[test]
fn a_link_opens_its_address_or_runs_on_press_but_not_both() {
    let mut app = testing::open(controls);
    app.click("Here");
    assert!(app.sees("Presses: 1"));
    assert_eq!(app.opened_url(), None);
    app.click("Docs");
    assert!(app.sees("Presses: 1"));
    assert_eq!(
        app.opened_url().as_deref(),
        Some("https://example.com/docs")
    );
}

static BUSY: Atom<bool> = atom(|| false);

#[widget]
fn save_page() -> impl View {
    let saves = use_state(0);
    column((
        text(("saves: ", saves)),
        button("new"),
        button("save").on_press(move || saves.update(|n| *n += 1)),
        when(!BUSY.get(), || button("cancel")),
    ))
}

// Bug: a press was lost when the control next to the button came or went during it.
#[test]
fn a_press_counts_when_the_next_control_leaves_during_it() {
    let mut app = testing::open(save_page);
    app.press("tab tab");
    let keystroke = Keystroke::parse("space").unwrap();
    let window = app.context().window_handle();
    app.context().dispatch_keystroke(window, keystroke.clone());
    app.change(|| BUSY.set(true));
    assert!(!app.sees("cancel"));
    app.context().update(|window, cx| {
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    });
    app.context().run_until_parked();
    assert!(app.sees("saves: 1"));
}
