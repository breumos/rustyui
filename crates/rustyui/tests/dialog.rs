//! Dialogs: the keyboard, what is behind, and where they are drawn.

use gpui::{Modifiers, px};
use rustyui::{prelude::*, testing};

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
    assert_eq!(app.focused_name().as_deref(), Some("Add to 0"));

    // Enter and Space reach the button that has the focus, and its own state is drawn again.
    app.press("enter");
    assert!(app.sees("Profile"), "Enter must not close the dialog");
    app.press("space");
    assert_eq!(app.focused_name().as_deref(), Some("Add to 2"));

    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("Done"));
    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("Add to 2"));
    app.press("shift-tab");
    assert_eq!(app.focused_name().as_deref(), Some("Done"));

    app.press("escape");
    assert!(!app.sees("Profile"));
    assert_eq!(app.focused_name().as_deref(), Some("Edit"));

    // A button that closes the dialog gives the focus back too.
    app.press("enter tab enter");
    assert!(!app.sees("Profile"));
    assert_eq!(app.focused_name().as_deref(), Some("Edit"));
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

    app.scroll("Line 3", 60.);
    assert_eq!(app.bounds("Line 3"), line, "the page scrolled");

    // A press on the panel keeps the dialog. A press beside it closes it and does nothing else.
    app.click("Nothing else works now.");
    assert!(app.sees("Sure?"));
    app.context().simulate_click(behind, Modifiers::none());
    assert!(!app.sees("Sure?"));
    assert!(app.sees("Pressed 0"));

    app.scroll("Line 3", 60.);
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
    assert_eq!(app.focused_name().as_deref(), Some("Fine"));
    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("Fine"));

    app.press("escape");
    assert!(app.sees("Outer") && !app.sees("Inner"));
    assert_eq!(app.focused_name().as_deref(), Some("More"));

    app.press("escape");
    assert!(!app.sees("Outer"));
    assert_eq!(app.focused_name().as_deref(), Some("Settings"));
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

#[widget]
fn tall_page() -> impl View {
    let open = use_state(false);
    column((
        button("Open").on_press(move || open.set(true)),
        dialog(open, "Tall", each(0..40, |n| *n, |n| button(("Row ", n)))),
    ))
}

#[test]
fn a_control_brought_into_view_has_room_for_its_focus_ring() {
    let mut app = testing::open(tall_page);
    app.click("Open");
    for _ in 0..25 {
        app.press("tab");
    }
    let name = app.focused_name().expect("something has the keyboard");
    // The panel ends 16 pixels above the window's edge, and the ring reaches 4 pixels further.
    let bottom = app.bounds(&name).bottom();
    assert!(bottom <= px(640. - 16. - 4.), "{name} ends at {bottom}");
}

static SIZE: Atom<u8> = atom(|| 1);

#[widget]
fn order_page() -> impl View {
    let open = use_state(false);
    column((
        button("Order").on_press(move || open.set(true)),
        dialog(
            open,
            "Your order",
            (
                select("Size", &SIZE, [(1, "Small"), (2, "Large")]),
                tooltip("Sends it now", button("Send")),
            ),
        ),
    ))
}

#[test]
fn a_select_and_a_tooltip_in_a_dialog_close_before_it() {
    let mut app = testing::open(order_page);
    app.press("tab enter");
    assert_eq!(app.focused_name().as_deref(), Some("Size"));

    // The list is above the dialog, so a press on an option reaches it.
    app.press("enter");
    app.click("Large");
    assert!(app.sees("Your order"));
    assert_eq!(app.get("Size").value.as_deref(), Some("Large"));
    assert_eq!(app.focused_name().as_deref(), Some("Size"));

    app.press("enter");
    app.press("escape");
    assert!(app.sees("Your order") && !app.sees("Small"));
    assert_eq!(app.focused_name().as_deref(), Some("Size"));

    app.press("enter");
    app.click_at(10., 10.);
    assert!(app.sees("Your order") && !app.sees("Small"));

    app.press("tab");
    app.advance(std::time::Duration::from_millis(600));
    assert!(app.sees("Sends it now"));
    app.press("escape");
    assert!(app.sees("Your order") && !app.sees("Sends it now"));
    assert_eq!(app.focused_name().as_deref(), Some("Send"));

    app.press("escape");
    assert!(!app.sees("Your order"));
    assert_eq!(app.focused_name().as_deref(), Some("Order"));
}

#[widget]
fn items_page() -> impl View {
    let items = use_state(vec![1, 2, 3]);
    let doomed = use_state(0);
    let open = use_state(false);
    column((
        button("Top"),
        each(
            items.get(),
            |n| *n,
            move |n| {
                button(("Delete ", n)).on_press(move || {
                    doomed.set(n);
                    open.set(true);
                })
            },
        ),
        dialog(
            open,
            "Sure?",
            button("Yes").on_press(move || {
                items.update(|items| items.retain(|n| *n != doomed.get()));
                open.set(false);
            }),
        ),
    ))
}

#[test]
fn focus_moves_to_a_neighbour_when_a_dialog_removes_what_had_it() {
    let mut app = testing::open(items_page);
    app.press("tab tab tab enter enter");
    assert!(!app.sees("Delete 2"));
    assert_eq!(app.focused_name().as_deref(), Some("Delete 1"));

    // Down to the last one, which has only a neighbour before it.
    app.press("enter enter");
    assert!(!app.sees("Delete 1"));
    assert_eq!(app.focused_name().as_deref(), Some("Top"));
    app.press("tab enter enter");
    assert!(!app.sees("Delete 3"));
    assert_eq!(app.focused_name().as_deref(), Some("Top"));
}
