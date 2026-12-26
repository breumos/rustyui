//! Dialogs: the keyboard, what is behind, and where they are drawn.

use gpui::{Modifiers, ScrollDelta, ScrollEvent, point, px};
use rustyui::{prelude::*, testing, testing::TestApp};

fn focused(app: &mut TestApp) -> String {
    app.focused().map(|entry| entry.name).unwrap_or_default()
}

#[widget]
fn counter() -> impl View {
    let count = use_state(0);
    button(f!("Add to {count}")).on_press(move || count.update(|n| *n += 1))
}

#[widget]
fn edit_page() -> impl View {
    let open = use_state(false);
    column((
        button("Edit").on_press(move || open.set(true)),
        button("Behind"),
        dialog(
            open,
            "Profile",
            (counter(), button("Done").on_press(move || open.set(false))),
        ),
    ))
}

#[test]
fn the_keyboard_stays_in_the_dialog_and_returns_to_what_had_it() {
    let mut app = testing::open(edit_page);
    app.press("tab enter");

    assert!(app.sees("Profile"));
    assert_eq!(focused(&mut app), "Add to 0");

    // Enter and Space reach the button that has the focus, and its own state is drawn again.
    app.press("enter");
    assert!(app.sees("Profile"), "Enter must not close the dialog");
    app.press("space");
    assert_eq!(focused(&mut app), "Add to 2");

    app.press("tab");
    assert_eq!(focused(&mut app), "Done");
    app.press("tab");
    assert_eq!(focused(&mut app), "Add to 2");
    app.press("shift-tab");
    assert_eq!(focused(&mut app), "Done");

    app.press("escape");
    assert!(!app.sees("Profile"));
    assert_eq!(focused(&mut app), "Edit");

    // A button that closes the dialog gives the focus back too.
    app.press("enter tab enter");
    assert!(!app.sees("Profile"));
    assert_eq!(focused(&mut app), "Edit");
}

#[widget]
fn busy_page() -> impl View {
    let open = use_state(false);
    let pressed = use_state(0);
    column((
        button("Behind").on_press(move || pressed.update(|n| *n += 1)),
        text(f!("Pressed {pressed}")),
        scroll(each(0..40, |n| *n, |n| text(format!("Line {n}")))).height(200),
        button("Open").on_press(move || open.set(true)),
        dialog(open, "Sure?", "Nothing else works now."),
    ))
}

#[test]
fn nothing_behind_the_dialog_can_be_used() {
    let mut app = testing::open(busy_page);
    let behind = app.bounds("Behind").center();
    let line = app.bounds("Line 3");
    app.click("Open");

    let wheel = ScrollEvent {
        position: line.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-60.))),
        ..ScrollEvent::default()
    };
    app.context().simulate_event(wheel.clone());
    assert_eq!(app.bounds("Line 3"), line, "the page scrolled");

    // A press on the panel keeps the dialog. A press beside it closes it and does nothing else.
    app.click("Nothing else works now.");
    assert!(app.sees("Sure?"));
    app.context().simulate_click(behind, Modifiers::none());
    assert!(!app.sees("Sure?"));
    assert!(app.sees("Pressed 0"));

    app.context().simulate_event(wheel);
    assert_ne!(app.bounds("Line 3"), line);
}

#[widget]
fn nested_page() -> impl View {
    let outer = use_state(false);
    let inner = use_state(false);
    column((
        button("Settings").on_press(move || outer.set(true)),
        dialog(
            outer,
            "Outer",
            (
                button("More").on_press(move || inner.set(true)),
                dialog(inner, "Inner", button("Fine")),
            ),
        ),
    ))
}

#[test]
fn escape_closes_only_the_dialog_on_top() {
    let mut app = testing::open(nested_page);
    app.press("tab enter enter");
    assert!(app.sees("Inner"));
    assert_eq!(focused(&mut app), "Fine");
    app.press("tab");
    assert_eq!(focused(&mut app), "Fine");

    app.press("escape");
    assert!(app.sees("Outer") && !app.sees("Inner"));
    assert_eq!(focused(&mut app), "More");

    app.press("escape");
    assert!(!app.sees("Outer"));
    assert_eq!(focused(&mut app), "Settings");
}

#[widget]
fn clipped_page() -> impl View {
    let open = use_state(false);
    column((
        spacer(),
        scroll((
            button("Open").on_press(move || open.set(true)),
            dialog(open, "Far", button("Inside")),
        ))
        .height(40),
    ))
    .grow()
}

#[test]
fn a_dialog_written_inside_a_small_scroll_covers_the_window() {
    let mut app = testing::open(clipped_page);
    app.click("Open");

    let title = app.bounds("Far").center();
    assert!((title.y - px(320.)).abs() < px(80.), "drawn at {title:?}");
    app.click_at(10., 10.);
    assert!(!app.sees("Far"), "the top corner is not covered");
}
