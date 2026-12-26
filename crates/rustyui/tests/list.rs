//! `list`: only visible rows are built, and rows keep their identity.

use gpui::px;
use rustyui::{prelude::*, testing};
use std::{cell::RefCell, collections::HashSet};

thread_local! {
    static BUILT: RefCell<HashSet<usize>> = RefCell::default();
}

#[widget]
fn long_page() -> impl View {
    column(list(
        0..10_000_usize,
        |n| *n,
        |n| {
            BUILT.with_borrow_mut(|built| built.insert(n));
            // Rows of different heights.
            column(text(("Row ", n))).height(20 + (n % 3) as i32 * 10)
        },
    ))
    .height(400)
}

#[test]
fn builds_only_rows_near_the_visible_area() {
    let mut app = testing::open(long_page);
    let built = || BUILT.with_borrow_mut(std::mem::take).len();
    assert!(app.sees("Row 0"));
    let on_open = built();
    assert!(on_open < 100, "{on_open} rows on open");

    for _ in 0..10 {
        app.scroll("Row 5", 30.);
        app.scroll("Row 12", -30.);
    }
    app.scroll("Row 5", 120.);
    assert!(!app.sees("Row 0") && app.sees("Row 8"));
    let after = built();
    assert!(after < 100, "{after} rows while scrolling");

    // The list takes the keyboard, and End jumps to the last row without building the rest.
    app.press("tab end");
    assert!(app.sees("Row 9999"));
    let at_end = built();
    assert!(at_end < 100, "{at_end} rows at the end");

    // Rows that were never measured must not make scrolling back jump to the start.
    app.press("pageup pageup");
    assert!(app.sees("Row 9970"), "{:?}", app.tree());
    app.press("home");
    assert!(app.sees("Row 0"));
}

static ITEMS: Atom<Vec<u32>> = atom(Vec::new);
static SUFFIX: Atom<u32> = atom(|| 0);

#[widget]
fn counting_row(id: u32) -> impl View {
    let count = use_state(0);
    button(("item ", id, " count ", count)).on_press(move || count.update(|n| *n += 1))
}

#[widget]
fn keyed_page() -> impl View {
    list(ITEMS.get(), |id| *id, counting_row).height(200)
}

#[test]
fn row_state_follows_its_key_after_an_insert_at_the_front() {
    let mut app = testing::open(keyed_page);
    app.change(|| ITEMS.set(vec![1, 2]));
    app.click("item 2 count 0");
    app.change(|| ITEMS.update(|items| items.insert(0, 3)));
    assert!(app.sees("item 3 count 0"), "the new first item shows");
    assert!(app.sees("item 2 count 1") && app.sees("item 1 count 0"));
}

#[widget]
fn plain_page() -> impl View {
    list(
        ITEMS.get(),
        |id| *id,
        |id| text(("item ", id, "/", SUFFIX.get())),
    )
    .height(200)
}

#[test]
fn removing_items_while_scrolled_to_the_end_shows_the_new_end() {
    let mut app = testing::open(plain_page);
    app.change(|| ITEMS.set((0..500).collect()));
    app.press("tab end");
    assert!(app.sees("item 499/0"));

    // Appending does not move the list.
    app.change(|| ITEMS.update(|items| items.push(500)));
    assert!(app.sees("item 499/0"));

    app.change(|| ITEMS.update(|items| items.truncate(300)));
    assert!(app.sees("item 299/0") && app.sees("item 295/0"));
    app.change(|| ITEMS.update(Vec::clear));
    assert!(!app.sees("item 0/0"));
}

#[test]
fn a_row_that_reads_an_atom_is_drawn_again() {
    let mut app = testing::open(plain_page);
    app.change(|| ITEMS.set(vec![1]));
    app.change(|| SUFFIX.set(7));
    assert!(app.sees("item 1/7"));
}

#[test]
fn equal_keys_draw_every_item_with_its_own_state() {
    let mut app = testing::open(keyed_page);
    app.change(|| ITEMS.set(vec![4, 4]));
    app.click("item 4 count 0");
    assert!(app.sees("item 4 count 0") && app.sees("item 4 count 1"));
}

#[widget]
fn unbounded_page() -> impl View {
    scroll(list(["alone"], |name| *name, text))
}

#[test]
fn a_list_without_a_bounded_height_still_shows_rows() {
    let mut app = testing::open(unbounded_page);
    assert!(app.sees("alone"));
}

#[widget]
fn rows_with_buttons() -> impl View {
    column(
        list(
            0..40,
            |n| *n,
            |n| row((text(("Row ", n)), spacer(), button(("Open ", n)))),
        )
        .gap(4)
        .height(200),
    )
    .width(300)
}

// Bug: the scrollbar is drawn over the right end of the rows.
#[test]
fn rows_leave_room_for_the_scrollbar() {
    let mut app = testing::open(rows_with_buttons);
    let right = app.bounds("Open 0").right();
    assert!(right <= px(292.), "the button ends at {right}");
}

// Bug: with the keyboard on a control in a row, the scroll keys do nothing.
#[test]
fn scroll_keys_work_from_a_control_in_a_row() {
    let mut app = testing::open(rows_with_buttons);
    app.press("tab tab");
    assert_eq!(app.focused().unwrap().name, "Open 0");
    // The first one takes the focused row out of view, and the second one still works.
    app.press("pagedown pagedown");
    assert!(app.sees("Row 11") && !app.sees("Row 0"), "{:?}", app.tree());
}

// Bug: a row that Tab reaches below the edge stays cut off, and Tab leaves the list after it.
#[test]
fn tab_scrolls_a_row_fully_into_view() {
    let mut app = testing::open(rows_with_buttons);
    app.press("tab");
    for n in 0..20 {
        app.press("tab");
        let name = format!("Open {n}");
        assert_eq!(app.focused().map(|entry| entry.name), Some(name.clone()));
        let button = app.bounds(&name);
        assert!(
            button.origin.y >= px(0.) && button.bottom() <= px(200.),
            "{name} is at {button:?}"
        );
    }
}

#[widget]
fn person(n: usize) -> impl View {
    let (open, name) = (use_state(false), use_state(String::new()));
    let edit = dialog(open, "Edit", (text_field("Name", name), button("Save")));
    column((button(("Edit ", n)).on_press(move || open.set(true)), edit))
}

#[widget]
fn people() -> impl View {
    list(0..100_usize, |n| *n, person).height(200)
}

// Bug: Down in the dialog of a row scrolled the list, and the row took the dialog and what was
// typed in it away.
#[test]
fn the_scroll_keys_stay_in_the_dialog_of_a_row() {
    let mut app = testing::open(people);
    let row = app.bounds("Edit 2");
    app.click("Edit 0");
    app.type_text("hello");
    app.press("down pagedown end");
    let field = app.focused().expect("the field has the keyboard");
    assert_eq!(field.value.as_deref(), Some("hello"));
    app.press("escape");
    assert_eq!(app.bounds("Edit 2"), row);
}

#[widget]
fn person_to_delete(n: usize) -> impl View {
    let open = use_state(false);
    column((
        button(("Delete ", n)).on_press(move || open.set(true)),
        dialog(open, "Sure?", (button("Yes"), button("No"))),
    ))
}

#[widget]
fn far_apart() -> impl View {
    list(0..30_usize, |n| *n, person_to_delete)
        .gap(100)
        .height(60)
}

// Bug: the list took Tab in the dialog of a row for one that leaves the row, and went on to the
// next row.
#[test]
fn tab_stays_in_the_dialog_of_a_row() {
    let mut app = testing::open(far_apart);
    app.click("Delete 0");
    let mut focus = Vec::new();
    for keys in ["tab", "tab", "shift-tab", "shift-tab"] {
        app.press(keys);
        focus.extend(app.focused_name());
    }
    assert_eq!(focus, ["No", "Yes", "No", "Yes"]);
}

#[widget]
fn person_in_place(n: usize) -> impl View {
    row((
        text_field("Name", use_state(String::new())).hide_label(),
        button(("Save ", n)),
    ))
}

#[widget]
fn people_in_place() -> impl View {
    list(0..100_usize, |n| *n, person_in_place).height(200)
}

// Bug: a row was dropped when it scrolled away while something was typed in it.
#[test]
fn a_row_with_the_keyboard_stays_when_it_scrolls_away() {
    let mut app = testing::open(people_in_place);
    app.press("tab tab");
    app.type_text("he");
    app.scroll("Save 2", 1000.);
    assert!(!app.sees("Save 0"));
    app.type_text("llo");
    let field = app.focused().expect("the field has the keyboard");
    assert_eq!(field.value.as_deref(), Some("hello"));

    // Tab goes on from the row, which comes back for it.
    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("Save 0"));
    assert!(app.sees("Save 0"));
}
