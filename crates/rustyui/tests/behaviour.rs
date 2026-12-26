//! Where Tab goes after a control is gone, nested wheel scrolling, long lists, names of scroll
//! areas, and a dialog that overflows.

use gpui::{Pixels, px};
use rustyui::{prelude::*, testing, testing::TestApp};

fn focused(app: &mut TestApp) -> Option<String> {
    app.focused().map(|entry| entry.name)
}

fn top(app: &mut TestApp, name: &str) -> Pixels {
    app.bounds(name).origin.y
}

#[widget]
fn vanishing() -> impl View {
    let reset = use_state(false);
    let saved = use_state(false);
    column((
        button("First"),
        when(!reset.get(), || {
            button("Reset").on_press(move || reset.set(true))
        }),
        button("Save")
            .on_press(move || saved.set(true))
            .disabled(saved.get()),
        button("Last"),
    ))
}

// Bug: after the focused control is removed or disabled, Tab starts again at the first one.
#[test]
fn tab_goes_on_from_where_a_removed_or_disabled_control_was() {
    for (keys, next) in [("tab", "Save"), ("shift-tab", "First")] {
        let mut app = testing::open(vanishing);
        app.press("tab tab enter");
        app.press(keys);
        assert_eq!(focused(&mut app).as_deref(), Some(next), "removed, {keys}");
    }
    let mut app = testing::open(vanishing);
    app.press("tab tab tab enter tab");
    assert_eq!(focused(&mut app).as_deref(), Some("Last"), "disabled");
}

#[widget]
fn removable_rows() -> impl View {
    let items = use_state(vec![1, 2, 3]);
    column((
        button("First"),
        list(
            items.get(),
            |n| *n,
            move |id| {
                button(("Remove ", id))
                    .on_press(move || items.update(|all| all.retain(|n| *n != id)))
            },
        )
        .height(200),
    ))
}

#[test]
fn tab_goes_on_from_where_a_removed_list_row_was() {
    let mut app = testing::open(removable_rows);
    app.press("tab tab tab tab enter tab");
    assert_eq!(focused(&mut app).as_deref(), Some("Remove 3"));
}

static NOTES: Atom<String> = atom(|| "1\n2\n3\n4\n5\n6\n7\n8".to_string());

#[widget]
fn nested() -> impl View {
    scroll((
        text("Top"),
        scroll(each(0..8, |n| *n, |n| text(("Inner ", n)))).height(60),
        list(0..8, |n| *n, |n| text(("Row ", n))).height(60),
        text_area("Notes", &NOTES),
        each(0..20, |n| *n, |n| text(("Line ", n))),
    ))
    .height(300)
}

// Bug: the wheel over an inner scroll area also scrolls what is around it.
#[test]
fn the_wheel_moves_an_inner_area_alone_until_its_end() {
    for over in ["Inner 1", "Row 1", "Notes"] {
        let mut app = testing::open(nested);
        let start = top(&mut app, "Top");
        app.scroll(over, 10.);
        assert_eq!(top(&mut app, "Top"), start, "over {over}");
    }
    for (over, end) in [("Inner 1", "Inner 6"), ("Row 1", "Row 6")] {
        let mut app = testing::open(nested);
        let start = top(&mut app, "Top");
        app.scroll(over, 1000.);
        assert_eq!(top(&mut app, "Top"), start, "over {over}");
        app.scroll(end, 10.);
        assert_eq!(
            start - top(&mut app, "Top"),
            px(10.),
            "at the end of {over}"
        );
    }
}

#[widget]
fn far_apart() -> impl View {
    column((
        list(
            0..6,
            |n| *n,
            |n| row((button(("Open ", n)), button(("More ", n)))),
        )
        .gap(70)
        .height(100),
        button("After"),
    ))
}

// Bug: with a large gap the next row does not show, so Tab leaves the list.
#[test]
fn tab_goes_to_the_next_row_of_a_list_that_does_not_show_yet() {
    let mut app = testing::open(far_apart);
    app.press("tab");
    let mut order = Vec::new();
    for n in 0..6 {
        order.extend([format!("Open {n}"), format!("More {n}")]);
    }
    for name in &order {
        app.press("tab");
        assert_eq!(focused(&mut app).as_ref(), Some(name));
        let button = app.bounds(name);
        assert!(
            button.origin.y >= px(0.) && button.bottom() <= px(100.),
            "{name} at {button:?}"
        );
    }
    app.press("tab");
    assert_eq!(focused(&mut app).as_deref(), Some("After"));
    app.press("shift-tab");
    for name in order.iter().rev() {
        assert_eq!(focused(&mut app).as_ref(), Some(name));
        app.press("shift-tab");
    }
}

#[widget]
fn named_areas() -> impl View {
    column((
        scroll(text("Entry")).label("Log").height(60),
        list(["one"], |n| *n, text).label("Files").height(60),
    ))
}

#[test]
fn scroll_and_list_are_read_by_their_labels() {
    let mut app = testing::open(named_areas);
    assert_eq!(app.get("Log").role, "ScrollView");
    assert_eq!(app.get("Files").role, "List");
}

#[widget]
fn tall_dialog() -> impl View {
    let open = use_state(true);
    dialog(open, "Terms", each(0..20, |n| *n, |n| text(("Clause ", n))))
}

// Bug: a dialog that overflows has no scrollbar, so nothing says that there is more.
#[test]
fn a_dialog_that_overflows_has_a_scrollbar() {
    let mut app = testing::open_sized(tall_dialog, 320., 200.);
    assert!(app.sees("Clause 0"));
    // The bottom of the track, at the right edge of the panel.
    app.click_at(300., 175.);
    assert!(!app.sees("Clause 0"));
}
