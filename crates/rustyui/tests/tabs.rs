//! `tabs`: keyboard, roles and which panel is built.

use rustyui::{prelude::*, testing};
use std::cell::Cell;

thread_local! {
    static OTHER_PANELS: Cell<u32> = const { Cell::new(0) };
}

#[widget]
fn settings(#[prop] start: usize) -> impl View {
    let open = use_state(start);
    tabs(
        "Settings",
        open,
        (
            tab("General", || text("Language")),
            tab("Privacy", || {
                OTHER_PANELS.set(OTHER_PANELS.get() + 1);
                text("Cookies")
            }),
            tab("About", || button("Licence")),
        ),
    )
}

fn page() -> impl View {
    column((button("Before"), settings()))
}

#[test]
fn arrow_keys_move_and_select_and_only_the_open_tab_is_a_tab_stop() {
    let mut app = testing::open(page);
    app.press("tab tab");
    assert_eq!(
        app.get("General").to_string(),
        r#"Tab "General" selected focused"#
    );
    assert_eq!(app.get("Settings").role, "TabList");
    let panel = app
        .tree()
        .into_iter()
        .find(|entry| entry.role == "TabPanel");
    assert_eq!(panel.expect("a panel").name, "General");
    assert_eq!(OTHER_PANELS.get(), 0, "closed panels are not built");

    for (key, name, shown) in [
        ("right", "Privacy", "Cookies"),
        ("end", "About", "Licence"),
        ("right", "General", "Language"),
        ("left", "About", "Licence"),
        ("home", "General", "Language"),
        ("right", "Privacy", "Cookies"),
    ] {
        app.press(key);
        assert_eq!(
            app.get(name).to_string(),
            format!(r#"Tab "{name}" selected focused"#),
            "after {key}"
        );
        assert!(app.sees(shown), "after {key}");
    }

    // The next Tab leaves the bar, and going back returns to the open tab.
    app.press("tab");
    assert!(app.focused().is_none_or(|entry| entry.role != "Tab"));
    app.press("shift-tab");
    assert_eq!(app.focused().expect("a tab").name, "Privacy");
}

fn past_the_end() -> impl View {
    column((button("Before"), settings().start(7)))
}

#[test]
fn a_position_past_the_end_shows_the_last_tab() {
    let mut app = testing::open(past_the_end);
    assert!(app.sees("Licence"));
    app.press("tab tab left");
    assert_eq!(app.focused().expect("a tab").name, "Privacy");
    assert!(app.sees("Cookies"));
}

static FIRST: Atom<usize> = atom(|| 0);

fn switched_off() -> impl View {
    tabs(
        "Off",
        &FIRST,
        (tab("One", || "first"), tab("Two", || "second")),
    )
    .disabled(true)
}

#[test]
fn disabled_tabs_take_no_press_and_no_focus() {
    let mut app = testing::open(switched_off);
    app.click("Two");
    app.press("tab right");
    assert!(app.sees("first") && app.focused().is_none());
    assert!(app.get("Two").disabled);
}
