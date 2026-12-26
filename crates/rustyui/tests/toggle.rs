//! `checkbox` and `switch`, used through the screen and the screen reader.

use rustyui::{prelude::*, testing};

static ON: Atom<bool> = atom(|| false);
static OFF: Atom<bool> = atom(|| false);

#[widget]
fn page() -> impl View {
    let disabled = OFF.get();
    column((
        checkbox("Agree", &ON).disabled(disabled),
        switch("Sound", &ON).disabled(disabled),
        button("Next"),
    ))
}

fn entry(app: &mut testing::TestApp, name: &str) -> String {
    app.get(name).to_string()
}

#[test]
fn click_space_and_enter_flip_them() {
    let mut app = testing::open(page);
    app.click("Agree");
    assert!(ON.get());
    app.click("Sound");
    assert!(!ON.get());
    app.click("Agree");
    app.change(|| ON.set(false));
    // The last click left the keyboard on the checkbox.
    app.press("space");
    assert!(ON.get(), "space on {:?}", app.focused());
    app.press("enter");
    assert!(!ON.get(), "enter on {:?}", app.focused());
    app.press("tab space");
    assert!(ON.get(), "space on {:?}", app.focused());
}

#[test]
fn they_follow_their_bind_and_say_their_state() {
    let mut app = testing::open(page);
    assert_eq!(entry(&mut app, "Agree"), r#"CheckBox "Agree" unchecked"#);
    assert_eq!(entry(&mut app, "Sound"), r#"Switch "Sound" unchecked"#);
    app.change(|| ON.set(true));
    assert_eq!(entry(&mut app, "Agree"), r#"CheckBox "Agree" checked"#);
    assert_eq!(entry(&mut app, "Sound"), r#"Switch "Sound" checked"#);
}

#[test]
fn disabled_ones_ignore_mouse_and_keyboard() {
    let mut app = testing::open(page);
    app.change(|| OFF.set(true));
    app.click("Agree");
    app.click("Sound");
    app.press("tab");
    assert_eq!(
        app.focused().map(|entry| entry.name).as_deref(),
        Some("Next")
    );
    app.press("shift-tab space enter");
    assert!(!ON.get());
    assert_eq!(
        entry(&mut app, "Sound"),
        r#"Switch "Sound" unchecked disabled"#
    );
}

#[widget]
fn inside_with() -> impl View {
    let on = use_state(false);
    on.with(|_| column((checkbox("Box", on), switch("Flip", on))))
}

#[test]
fn a_control_can_be_built_inside_with_of_its_own_value() {
    let mut app = testing::open(inside_with);
    app.click("Box");
    assert_eq!(entry(&mut app, "Flip"), r#"Switch "Flip" checked"#);
}
