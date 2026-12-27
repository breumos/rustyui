//! How tall and wide built-in widgets are.

use gpui::px;
use rustyui::{prelude::*, testing};

const PICTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fixtures/blue.png");
static TYPED: Atom<String> = atom(String::new);
static PICKED: Atom<usize> = atom(|| 0);
static AGREED: Atom<bool> = atom(|| false);
const GROWING: [&str; 4] = ["Go", "Name", "Notes", "Colour"];

fn form(grow: bool) -> impl View {
    let go = button("Go");
    let name = text_field("Name", &TYPED);
    let notes = text_area("Notes", &TYPED);
    let colour = select("Colour", &PICKED, [(0, "Red")]);
    let (go, name, notes, colour) = if grow {
        (go.grow(), name.grow(), notes.grow(), colour.grow())
    } else {
        (go, name, notes, colour)
    };
    column((
        go,
        "after Go",
        name,
        "after Name",
        notes,
        "after Notes",
        colour,
        "after Colour",
    ))
    .height(600)
}

fn plain() -> impl View {
    form(false)
}

fn grown() -> impl View {
    form(true)
}

#[test]
fn grow_in_a_column_leaves_every_height_alone() {
    let (mut plain, mut grown) = (testing::open(plain), testing::open(grown));
    for name in GROWING {
        let (was, is) = (plain.bounds(name), grown.bounds(name));
        assert_eq!(
            (is.origin.y, is.size.height),
            (was.origin.y, was.size.height),
            "{name}"
        );
        let after = format!("after {name}");
        assert_eq!(grown.bounds(&after), plain.bounds(&after), "{after}");
    }
}

fn widths() -> impl View {
    column((
        column(button("Start").grow()).align(Align::Start),
        row((button("Beside").grow(), button("Other"))),
        row(column(button("Nested").grow())
            .align(Align::Start)
            .width(300)),
    ))
    .width(500)
}

#[test]
fn grow_widens_in_a_column_and_in_a_row() {
    let mut app = testing::open(widths);
    assert_eq!(app.bounds("Start").size.width, px(500.));
    let other = app.bounds("Other").size.width;
    assert_eq!(app.bounds("Beside").size.width, px(500.) - other);
    assert_eq!(app.bounds("Nested").size.width, px(300.));
}

fn controls() -> impl View {
    column((button("Save"), checkbox("Agree", &AGREED))).align(Align::Start)
}

#[test]
fn controls_grow_taller_with_the_text_of_the_theme() {
    let mut app = testing::open(controls);
    assert_eq!(app.bounds("Save").size.height, px(32.));
    assert_eq!(app.bounds("Agree").size.height, px(32.));
    app.change(|| {
        THEME.set(Theme {
            text_size: 21.,
            ..Theme::light()
        });
    });
    assert_eq!(app.bounds("Save").size.height, px(48.));
    assert_eq!(app.bounds("Agree").size.height, px(48.));
}

fn lists() -> impl View {
    let rows = |label: &str| list(0..3, |n| *n, text).label(label);
    scroll((rows("Tall").min_height(300), rows("Low").max_height(80))).height(600)
}

#[test]
fn a_list_keeps_its_least_and_most_height() {
    let mut app = testing::open(lists);
    assert_eq!(app.bounds("Tall").size.height, px(300.));
    assert_eq!(app.bounds("Low").size.height, px(80.));
}

fn padded_pictures() -> impl View {
    column((
        image(PICTURE, "Least").min_width(200).padding(10),
        image(PICTURE, "Most").width(400).max_width(50).padding(10),
    ))
    .align(Align::Start)
}

#[test]
fn a_padded_image_keeps_its_least_and_most_width() {
    let mut app = testing::open(padded_pictures);
    assert_eq!(app.bounds("Least").size.width, px(180.));
    assert_eq!(app.bounds("Most").size.width, px(30.));
}
