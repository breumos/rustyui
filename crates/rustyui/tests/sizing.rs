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

fn grown_list() -> impl View {
    scroll((text("Top"), list(0..3, |n| *n, text).grow().label("Grown"))).height(600)
}

#[test]
fn a_grown_list_keeps_its_least_height_where_nothing_bounds_it() {
    let mut app = testing::open(grown_list);
    assert_eq!(app.bounds("Grown").size.height, px(120.));
}

fn wide_list() -> impl View {
    row((
        list(0..3, |n| *n, text).min_width(300).label("Wide"),
        text("Rest").width(900),
    ))
    .width(500)
}

#[test]
fn a_list_keeps_its_least_width() {
    let mut app = testing::open(wide_list);
    assert_eq!(app.bounds("Wide").size.width, px(300.));
}

fn sized_in_a_column() -> impl View {
    column((
        button("Go").width(120).grow(),
        text_field("Name", &TYPED).width(120).grow(),
    ))
    .width(500)
}

#[test]
fn a_width_wins_over_grow_in_a_column() {
    let mut app = testing::open(sized_in_a_column);
    assert_eq!(app.bounds("Go").size.width, px(120.));
    assert!(app.bounds("Name").size.width <= px(120.));
}

fn sized_in_a_row() -> impl View {
    column((
        row((button("A").width(100).grow(), button("B").width(200).grow())).width(500),
        row((
            select("One", &PICKED, [(0, "Red")]).width(100).grow(),
            select("Two", &PICKED, [(0, "Red")]).width(200).grow(),
        ))
        .width(500),
        row((button("C").width(300).grow(), button("D").width(300).grow())).width(400),
    ))
}

#[test]
fn a_growing_control_starts_at_its_width_in_a_row_and_shrinks_when_it_is_tight() {
    let mut app = testing::open(sized_in_a_row);
    let mut width = |name| app.bounds(name).size.width;
    assert_eq!((width("A"), width("B")), (px(200.), px(300.)));
    assert_eq!((width("One"), width("Two")), (px(200.), px(300.)));
    assert_eq!((width("C"), width("D")), (px(200.), px(200.)));
}

fn with_tips() -> impl View {
    column((
        row((
            tooltip("Saves the file", button("Save").grow()),
            button("Cancel"),
        ))
        .width(500),
        row((
            tooltip("Who", select("Who", &PICKED, [(0, "Me")]).grow()),
            button("Ok").width(100),
        ))
        .width(500),
        row((
            tooltip("Starts at 100", button("E").width(100).grow()),
            button("F").width(200).grow(),
        ))
        .width(500),
    ))
}

#[test]
fn grow_reaches_the_row_through_a_tooltip() {
    let mut app = testing::open(with_tips);
    let mut width = |name| app.bounds(name).size.width;
    assert_eq!(width("Save"), px(500.) - width("Cancel"));
    assert_eq!(width("Who"), px(400.));
    assert_eq!((width("E"), width("F")), (px(200.), px(300.)));
}

const LABEL: &str = "Remove every finished task from the list";

fn narrow_button() -> impl View {
    column(button(LABEL).width(120)).align(Align::Start)
}

#[test]
fn a_long_label_wraps_inside_the_width_of_its_button() {
    let mut app = testing::open(narrow_button);
    // `bounds` gives the button for its name, so the text of the label is asked for itself.
    let texts = app
        .context()
        .update(|window, _| gpui_base::test_support::texts(window));
    let label = texts.iter().find(|text| text.text() == LABEL).unwrap();
    assert!(
        label.bounds().size.width <= px(120.),
        "{:?}",
        label.bounds()
    );
}

const TIGHT: &str = "Archive every project that nobody has opened";
const WORD: &str = "Supercalifragilisticexpialidocious";
const DASHED: &str = "Internationalisation\u{2013}localisation";

fn wrapping_buttons() -> impl View {
    column((
        button(LABEL).width(120),
        row((
            text("A long text that takes most of the row for itself").width(220),
            button(TIGHT).small().grow(),
        ))
        .width(300),
        button("Low").small().width(120),
        button("Usual").grow(),
        button("Tall").large().width(120),
        button(WORD).width(60),
        button(DASHED).width(120),
    ))
    .width(500)
}

#[test]
fn a_button_grows_to_show_all_of_a_wrapped_label() {
    let mut app = testing::open(wrapping_buttons);
    let texts = app
        .context()
        .update(|window, _| gpui_base::test_support::texts(window));
    for name in [LABEL, TIGHT, WORD, DASHED] {
        let label = texts.iter().find(|text| text.text() == name).unwrap();
        let (label, button) = (label.bounds(), app.bounds(name));
        assert!(
            label.top() > button.top() && label.bottom() < button.bottom(),
            "{name}: label {label:?} in button {button:?}"
        );
    }
    let mut height = |name| app.bounds(name).size.height;
    assert_eq!(
        (height("Low"), height("Usual"), height("Tall")),
        (px(24.), px(32.), px(40.))
    );
}

fn half_fields() -> impl View {
    let half = |name| text_field(name, &TYPED).width(percent(50));
    let fixed = |name| text_field(name, &TYPED).width(156);
    column((
        row((half("First"), half("Last"))).gap(8),
        row((fixed("Fixed first"), fixed("Fixed last"))).gap(8),
        select("Tenth", &PICKED, [(0, "Red")]).width(percent(10)),
    ))
    .align(Align::Stretch)
    .width(320)
}

// Bug (V2): a field with a width in percent was never narrower than 200.
#[test]
fn two_half_fields_with_a_gap_fit_their_row() {
    let mut app = testing::open(half_fields);
    for (name, fixed) in [("First", "Fixed first"), ("Last", "Fixed last")] {
        let (half, fixed) = (app.bounds(name), app.bounds(fixed));
        assert_eq!((half.left(), half.right()), (fixed.left(), fixed.right()));
    }
    assert_eq!(app.bounds("Tenth").size.width, px(32.));
}
