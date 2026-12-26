//! Tooltips and toasts.

use gpui::{Modifiers, point, px};
use rustyui::{prelude::*, testing, testing::TestApp};
use std::time::Duration;

fn ms(app: &mut TestApp, time: u64) {
    app.advance(Duration::from_millis(time));
}

#[widget]
fn save_page() -> impl View {
    column((
        tooltip("Writes it to disk", button("Save")),
        button("Other"),
    ))
}

#[test]
fn a_tooltip_follows_the_keyboard_and_the_pointer() {
    let tip = "Writes it to disk";
    let mut app = testing::open(save_page);
    // The pointer starts in the corner, over the first button.
    app.context()
        .simulate_mouse_move(point(px(500.), px(500.)), None, Modifiers::none());

    app.press("tab");
    assert!(!app.sees(tip), "it waits a moment");
    ms(&mut app, 600);
    assert_eq!(app.get(tip).role, "Tooltip");
    let tree = app
        .context()
        .update(|window, _| window.debug_a11y_tree_json().unwrap_or_default());
    assert!(
        tree.contains(&format!(r#""description": "{tip}""#)),
        "{tree}"
    );

    app.press("tab");
    ms(&mut app, 400);
    assert!(!app.sees(tip), "it stays after the focus left");

    for key in ["escape", "enter"] {
        app.press("shift-tab");
        ms(&mut app, 600);
        assert!(app.sees(tip));
        app.press(key);
        assert!(!app.sees(tip), "{key} does not hide it");
        app.press("tab");
        ms(&mut app, 400);
    }

    app.hover("Save");
    ms(&mut app, 600);
    assert!(app.sees(tip));
    app.hover("Other");
    ms(&mut app, 400);
    assert!(!app.sees(tip), "it stays after the pointer left");

    // A press hides it, and the focus that the press brings does not show it again.
    app.hover("Save");
    ms(&mut app, 600);
    app.click("Save");
    ms(&mut app, 600);
    assert!(!app.sees(tip));
}

#[widget]
fn messages_page() -> impl View {
    column((
        button("Save").on_press(|| toast("Saved")),
        button("Fail").on_press(|| toast_error("Disk is full")),
    ))
}

#[test]
fn each_toast_leaves_on_its_own_time() {
    let mut app = testing::open(messages_page);
    app.click("Save");
    ms(&mut app, 2000);
    app.click("Fail");
    app.click("Save");

    let shown = |app: &mut TestApp| {
        let tree = app.tree().into_iter();
        tree.filter(|entry| entry.role == "Status" || entry.role == "Alert")
            .map(|entry| format!("{} {}", entry.role, entry.name))
            .collect::<Vec<_>>()
    };
    let all = ["Status Saved", "Alert Disk is full", "Status Saved"];
    assert_eq!(shown(&mut app), all);

    ms(&mut app, 2100);
    assert_eq!(shown(&mut app), all[1..]);
    ms(&mut app, 2000);
    assert!(shown(&mut app).is_empty());
}

#[test]
fn a_toast_that_outlives_the_window_does_not_panic() {
    let mut app = testing::open(messages_page);
    app.click("Save");
    app.context().update(|window, _| window.remove_window());
    ms(&mut app, 5000);
}

static ALONE: Atom<String> = atom(String::new);
static TIPPED: Atom<String> = atom(String::new);

#[widget]
fn fields_page() -> impl View {
    column((
        text_field("Alone", &ALONE),
        tooltip("A hint", text_field("Tipped", &TIPPED)),
    ))
}

#[test]
fn a_tooltip_does_not_change_the_size_of_its_child() {
    let mut app = testing::open(fields_page);
    assert_eq!(app.bounds("Tipped").size, app.bounds("Alone").size);
}
