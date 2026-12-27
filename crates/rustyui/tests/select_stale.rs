//! When a pick in `select` or `radio_group` is written: at once, unless the options on the screen
//! may be out of date.

use gpui::Keystroke;
use rustyui::{prelude::*, testing};

static FRUIT: Atom<u8> = atom(|| 1);
static COUNT: Atom<usize> = atom(|| 3);
static SHOWN: Atom<bool> = atom(|| true);

fn fruits() -> Vec<(u8, &'static str)> {
    let fruits = [(1, "Apple"), (2, "Banana"), (3, "Cherry")];
    fruits.into_iter().take(COUNT.get()).collect()
}

#[widget]
fn picker() -> impl View {
    column((when(SHOWN.get(), || select("Fruit", &FRUIT, fruits())),))
}

#[widget]
fn radios() -> impl View {
    radio_group("Fruit", &FRUIT, fruits())
}

fn key(name: &'static str) -> Keystroke {
    Keystroke::parse(name).expect("a key")
}

#[test]
fn enter_does_not_choose_an_option_that_was_just_removed() {
    let mut app = testing::open(picker);
    app.press("tab enter end");
    app.context().update(|window, cx| {
        COUNT.set(2);
        window.dispatch_keystroke(key("enter"), cx);
    });
    app.change(|| {});
    app.change(|| assert_eq!(FRUIT.get(), 1, "the removed option was chosen"));
    assert_eq!(
        app.get("Fruit").to_string(),
        r#"ComboBox "Fruit" value "Apple" collapsed focused"#
    );
}

#[test]
fn a_pick_is_written_before_the_next_drawing() {
    let mut app = testing::open(picker);
    app.press("tab enter end");
    app.context().update(|window, cx| {
        window.dispatch_keystroke(key("enter"), cx);
        assert_eq!(FRUIT.get(), 3);
    });
}

#[test]
fn a_pick_stays_when_the_select_leaves_before_the_next_drawing() {
    let mut app = testing::open(picker);
    app.press("tab enter end");
    app.context().update(|window, cx| {
        window.dispatch_keystroke(key("enter"), cx);
        SHOWN.set(false);
    });
    app.change(|| {});
    app.change(|| assert_eq!(FRUIT.get(), 3, "the pick was lost"));
}

#[test]
fn arrows_do_not_choose_a_radio_button_that_was_just_removed() {
    let mut app = testing::open(radios);
    app.press("tab down");
    app.context().update(|window, cx| {
        COUNT.set(2);
        window.dispatch_keystroke(key("down"), cx);
    });
    app.change(|| {});
    app.change(|| assert_eq!(FRUIT.get(), 2, "the removed option was chosen"));
}

static ON_SECOND: Atom<bool> = atom(|| false);
static FIRST_DAY: Atom<u8> = atom(|| 1);
static SECOND_DAY: Atom<u8> = atom(|| 1);

#[widget]
fn day_of_a_record() -> impl View {
    let day = if ON_SECOND.get() {
        &SECOND_DAY
    } else {
        &FIRST_DAY
    };
    select("Fruit", day, fruits())
}

#[test]
fn a_waiting_pick_is_written_to_the_value_it_was_picked_for() {
    let mut app = testing::open(day_of_a_record);
    app.press("tab enter end");
    app.context().update(|window, cx| {
        ON_SECOND.set(true);
        window.dispatch_keystroke(key("enter"), cx);
    });
    app.change(|| {});
    app.change(|| {
        let days = (FIRST_DAY.get(), SECOND_DAY.get());
        assert_eq!(days, (3, 1), "the other value was written");
    });
    assert_eq!(
        app.get("Fruit").to_string(),
        r#"ComboBox "Fruit" value "Apple" collapsed focused"#
    );
}
