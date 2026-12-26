//! `select` and `radio_group`, used through the screen and the screen reader.

use rustyui::{prelude::*, testing};

static FRUIT: Atom<u8> = atom(|| 0);
static OFF: Atom<bool> = atom(|| false);

fn fruits() -> [(u8, &'static str); 3] {
    [(1, "Apple"), (2, "Banana"), (3, "Cherry")]
}

#[widget]
fn picker() -> impl View {
    column((
        select("Fruit", &FRUIT, fruits())
            .placeholder("Pick one")
            .disabled(OFF.get()),
        button("Next"),
    ))
}

#[widget]
fn low_picker() -> impl View {
    column((column(()).height(580), select("Fruit", &FRUIT, fruits())))
}

#[widget]
fn long_picker() -> impl View {
    let numbers = (1..=60).map(|number| (number, format!("Item {number}")));
    select("Fruit", &FRUIT, numbers.collect::<Vec<_>>())
}

#[widget]
fn radios() -> impl View {
    column((
        radio_group("Fruit", &FRUIT, fruits()).disabled(OFF.get()),
        button("Next"),
    ))
}

fn entry(app: &mut testing::TestApp, name: &str) -> String {
    app.get(name).to_string()
}

#[test]
fn select_chooses_with_the_keyboard_alone() {
    for opening in ["enter", "space", "down"] {
        let mut app = testing::open(picker);
        app.press("tab");
        app.press(opening);
        assert_eq!(
            entry(&mut app, "Fruit"),
            r#"ComboBox "Fruit" value "Pick one" expanded"#,
            "opened with {opening}"
        );
        app.press("down enter");
        assert_eq!(
            entry(&mut app, "Fruit"),
            r#"ComboBox "Fruit" value "Banana" collapsed focused"#
        );
    }
}

#[test]
fn select_moves_with_arrows_home_end_and_typing() {
    let mut app = testing::open(picker);
    app.press("tab enter end enter");
    assert!(app.sees("Cherry"));
    app.press("enter home enter");
    assert!(app.sees("Apple"));
    app.press("enter down down down up enter");
    assert!(app.sees("Banana"));
    app.press("enter");
    app.type_text("ch");
    app.press("enter");
    assert!(app.sees("Cherry"));
}

#[test]
fn escape_keeps_the_value_and_returns_to_the_button() {
    let mut app = testing::open(picker);
    app.change(|| FRUIT.set(1));
    app.press("tab enter down escape");
    assert!(!app.sees("Banana"), "the list is still open");
    assert_eq!(
        entry(&mut app, "Fruit"),
        r#"ComboBox "Fruit" value "Apple" collapsed focused"#
    );
}

#[test]
fn open_select_says_which_option_is_chosen() {
    let mut app = testing::open(picker);
    app.change(|| FRUIT.set(2));
    app.click("Fruit");
    assert_eq!(
        entry(&mut app, "Apple"),
        r#"ListBoxOption "Apple" unselected"#
    );
    assert!(entry(&mut app, "Banana").starts_with(r#"ListBoxOption "Banana" selected"#));
    app.click("Cherry");
    assert_eq!(
        entry(&mut app, "Fruit"),
        r#"ComboBox "Fruit" value "Cherry" collapsed focused"#
    );
}

#[test]
fn select_closes_on_its_button_outside_and_tab() {
    let mut app = testing::open(picker);
    app.click("Fruit");
    app.click("Fruit");
    assert!(!app.sees("Banana"), "a second press leaves it open");

    app.click("Fruit");
    app.click_at(800., 600.);
    assert!(!app.sees("Banana"), "a press outside leaves it open");
    assert_eq!(app.focused_name().as_deref(), Some("Fruit"));

    app.press("enter tab");
    assert!(!app.sees("Banana"), "Tab leaves it open");
}

#[test]
fn select_follows_its_bind() {
    let mut app = testing::open(picker);
    app.change(|| FRUIT.set(3));
    assert!(app.sees("Cherry"));
    app.change(|| FRUIT.set(9));
    assert!(!app.sees("Cherry"));
    assert!(app.sees("Pick one"));
}

#[test]
fn disabled_select_ignores_mouse_and_keyboard() {
    let mut app = testing::open(picker);
    app.change(|| OFF.set(true));
    app.click("Fruit");
    assert!(!app.sees("Banana"));
    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("Next"));
    app.press("shift-tab down enter");
    assert!(!app.sees("Banana"));
    assert_eq!(
        entry(&mut app, "Fruit"),
        r#"ComboBox "Fruit" value "Pick one" collapsed disabled"#
    );
}

#[test]
fn select_near_the_bottom_opens_upwards() {
    let mut app = testing::open(low_picker);
    let button = app.bounds("Fruit");
    app.click("Fruit");
    for name in ["Apple", "Banana", "Cherry"] {
        let option = app.bounds(name);
        assert!(option.bottom() <= button.top(), "{name} at {option:?}");
        assert!(f32::from(option.top()) >= 0.);
    }
}

#[test]
fn long_list_scrolls_to_the_option_with_the_keyboard() {
    let mut app = testing::open(long_picker);
    app.press("tab enter end");
    let last = app.bounds("Item 60");
    assert!(f32::from(last.bottom()) <= 640., "at {last:?}");
    app.press("enter");
    assert!(app.sees("Item 60"));
}

#[test]
fn radio_group_is_one_tab_stop_and_arrows_choose() {
    let mut app = testing::open(radios);
    app.change(|| FRUIT.set(2));
    app.press("tab");
    assert_eq!(
        entry(&mut app, "Banana"),
        r#"RadioButton "Banana" checked selected focused"#
    );
    app.press("down");
    assert_eq!(
        entry(&mut app, "Cherry"),
        r#"RadioButton "Cherry" checked selected focused"#
    );
    assert_eq!(
        entry(&mut app, "Banana"),
        r#"RadioButton "Banana" unchecked unselected"#
    );
    app.press("down");
    assert!(entry(&mut app, "Apple").contains(" checked"));
    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("Next"));
}

#[test]
fn radio_group_follows_its_bind() {
    let mut app = testing::open(radios);
    app.change(|| FRUIT.set(3));
    assert!(entry(&mut app, "Cherry").contains(" checked"));
    app.change(|| FRUIT.set(9));
    for name in ["Apple", "Banana", "Cherry"] {
        assert!(entry(&mut app, name).contains("unchecked"), "{name}");
    }
}

#[test]
fn disabled_radio_group_ignores_mouse_and_keyboard() {
    let mut app = testing::open(radios);
    app.change(|| OFF.set(true));
    app.click("Banana");
    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("Next"));
    app.press("shift-tab space down");
    assert_eq!(
        entry(&mut app, "Banana"),
        r#"RadioButton "Banana" unchecked unselected disabled"#
    );
    assert_eq!(
        entry(&mut app, "Apple"),
        r#"RadioButton "Apple" unchecked unselected disabled"#
    );
}

#[widget]
fn covering_picker() -> impl View {
    let presses = use_state(0);
    column((
        select("Fruit", &FRUIT, fruits()),
        column(()).height(300),
        button("Save").on_press(move || presses.update(|n| *n += 1)),
        text(f!("Presses: {presses}")),
    ))
}

#[test]
fn the_press_that_closes_a_select_does_nothing_else() {
    let mut app = testing::open(covering_picker);
    app.click("Fruit");
    app.click("Save");
    assert!(!app.sees("Banana"), "the list is still open");
    assert!(app.sees("Presses: 0"), "the button under it was pressed");
}

#[test]
fn a_long_list_has_a_scrollbar() {
    let mut app = testing::open(long_picker);
    app.click("Fruit");
    let first = app.bounds("Item 1");
    // A press near the lower end of the track, at the right edge of the list.
    app.click_at(f32::from(first.right()) - 3., f32::from(first.top()) + 250.);
    assert!(
        entry(&mut app, "Fruit").contains("expanded"),
        "an option was chosen: there is no scrollbar there"
    );
    assert!(!app.sees("Item 1"), "the list did not scroll");
}

#[widget]
fn radios_inside_with() -> impl View {
    let fruit = use_state(1);
    fruit.with(|_| column(radio_group("Fruit", fruit, fruits())))
}

#[test]
fn a_radio_group_can_be_built_inside_with_of_its_own_value() {
    let mut app = testing::open(radios_inside_with);
    app.click("Banana");
    assert!(entry(&mut app, "Banana").contains(" checked"));
}

#[widget]
fn middle_picker() -> impl View {
    column((
        button("First"),
        button("Before"),
        select("Fruit", &FRUIT, fruits()),
        button("After"),
        button("Last"),
    ))
}

#[test]
fn tab_from_an_open_select_goes_to_its_neighbour() {
    let mut app = testing::open(middle_picker);
    app.press("tab tab tab enter");
    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("After"));
    assert!(!app.sees("Banana"), "Tab leaves it open");

    app.press("shift-tab enter shift-tab");
    assert_eq!(app.focused_name().as_deref(), Some("Before"));
    assert!(!app.sees("Banana"), "Shift+Tab leaves it open");
}

#[widget]
fn select_in_scroll() -> impl View {
    let lines = each(0..60, |n| *n, |n| text(("Line ", n)));
    scroll((select("Fruit", &FRUIT, fruits()), lines)).height(400)
}

// Bug: Page Down with the options open moved the page away under them.
#[test]
fn the_page_stays_while_the_options_are_open() {
    let mut app = testing::open(select_in_scroll);
    let line = app.bounds("Line 9");
    app.click("Fruit");
    app.press("pagedown");
    app.press("escape");
    assert_eq!(app.bounds("Line 9"), line);
}
