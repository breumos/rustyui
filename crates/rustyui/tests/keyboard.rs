//! The keyboard is never lost, and never lands in the field of another row.

use gpui::px;
use rustyui::{prelude::*, testing, testing::TestApp};

fn focused(app: &mut TestApp) -> String {
    app.focused_name().unwrap_or_default()
}

#[widget]
fn address(on: State<bool>) -> impl View {
    let text = use_state(String::new());
    column(when(on.get(), move || {
        row((
            text_field("Town", text),
            button("Close").on_press(move || on.set(false)),
            text_field("Zip", text),
        ))
    }))
}

#[widget]
fn inline_form() -> impl View {
    let on = use_state(true);
    column((button("First"), address(on), button("Last")))
}

// Bug: Tab did nothing for good after the focused control left together with its neighbours.
#[test]
fn tab_works_after_a_control_and_its_neighbours_are_gone() {
    for (keys, next) in [("tab", "First"), ("shift-tab", "Last")] {
        let mut app = testing::open(inline_form);
        app.click("Close");
        app.press(keys);
        assert_eq!(focused(&mut app), next, "{keys}");
    }
}

#[widget]
fn field_row(n: u32) -> impl View {
    text_field(("Edit ", n), use_state(String::new())).hide_label()
}

#[widget]
fn field_rows() -> impl View {
    list(0..40_u32, |n| *n, field_row).height(200)
}

// Bug: a field that was cut off by the edge of its list stopped the app when it got the keyboard.
#[test]
fn a_field_at_the_edge_of_a_list_comes_into_view_with_the_keyboard() {
    let mut app = testing::open(field_rows);
    app.press("tab");
    let forward = (0..20).map(|n| ("tab", n));
    let back = (0..19).rev().map(|n| ("shift-tab", n));
    for (keys, n) in forward.chain(back) {
        app.press(keys);
        let name = format!("Edit {n}");
        assert_eq!(focused(&mut app), name);
        let field = app.bounds(&name);
        assert!(
            field.top() >= px(0.) && field.bottom() <= px(200.),
            "{name} is at {field:?}"
        );
    }

    let mut app = testing::open(field_rows);
    app.scroll("Edit 2", 10.);
    assert!(app.bounds("Edit 0").top() < px(0.));
    app.click("Edit 0");
    app.type_text("a");
    let field = app.focused().expect("the field has the keyboard");
    assert_eq!(field.to_string(), r#"TextInput "Edit 0" value "a" focused"#);
    assert!(app.bounds("Edit 0").top() >= px(0.));
}

static PEOPLE: Atom<Vec<u32>> = atom(|| vec![0, 1, 2]);

#[widget]
fn person(n: u32) -> impl View {
    let (open, name) = (use_state(false), use_state(String::new()));
    let nick = use_state(String::new());
    row((
        text_field(("Name ", n), name),
        button(("Edit ", n)).on_press(move || open.set(true)),
        dialog(open, "Edit", text_field("Nick", nick)),
    ))
}

#[widget]
fn people() -> impl View {
    list(PEOPLE.get(), |n| *n, person).height(300)
}

// Bug: what was typed went on into the field of the next row.
#[test]
fn a_row_removed_under_its_dialog_sends_no_letters_to_another_row() {
    for (keys, next) in [("tab", "Name 2"), ("shift-tab", "Edit 0")] {
        let mut app = testing::open(people);
        app.click("Edit 1");
        app.type_text("ab");
        app.change(|| PEOPLE.update(|people| people.retain(|n| *n != 1)));
        app.type_text("y");
        for n in [0, 2] {
            let name = app.get(&format!("Name {n}"));
            assert_eq!(name.value.unwrap_or_default(), "");
        }
        // Tab goes on from where the row was.
        app.press(keys);
        assert_eq!(focused(&mut app), next, "{keys}");
    }
}
