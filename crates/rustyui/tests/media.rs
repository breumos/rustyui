//! Images and icons.

use gpui::{px, size};
use rustyui::{prelude::*, testing};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fixtures");

#[widget]
fn pictures() -> impl View {
    column((
        image(f!("{FIXTURES}/blue.png"), "A png"),
        image(f!("{FIXTURES}/blue.jpg"), "A jpg").width(100),
        image(f!("{FIXTURES}/blue.svg"), "An svg").height(40),
        decorative_image(f!("{FIXTURES}/blue.png")),
    ))
}

#[test]
fn an_image_has_its_own_size_and_keeps_its_proportions() {
    let mut app = testing::open(pictures);
    assert_eq!(app.bounds("A png").size, size(px(40.), px(20.)));
    assert_eq!(app.bounds("A jpg").size, size(px(100.), px(50.)));
    assert_eq!(app.bounds("An svg").size, size(px(80.), px(40.)));
    // The decorative image is not one of them.
    let names: Vec<_> = app.tree().iter().map(ToString::to_string).collect();
    assert_eq!(
        names,
        [r#"Image "A png""#, r#"Image "A jpg""#, r#"Image "An svg""#]
    );
}

#[widget]
fn lost_picture() -> impl View {
    image("no/such/file.png", "A lost cat")
}

#[test]
fn a_missing_image_shows_its_description() {
    let mut app = testing::open(lost_picture);
    assert!(app.sees("A lost cat"));
}

#[test]
#[should_panic(expected = "there is no icon \"searh\". Icons: check, x, plus")]
fn an_unknown_icon_name_lists_the_valid_ones() {
    let _ = icon("searh");
}

#[widget]
fn framed_picture() -> impl View {
    column((
        image(f!("{FIXTURES}/blue.png"), "Framed")
            .width(100)
            .padding(10),
        "after",
    ))
}

#[test]
fn padding_keeps_an_image_away_from_the_edge_of_its_box() {
    let mut app = testing::open(framed_picture);
    let picture = app.bounds("Framed");
    assert_eq!(picture.origin, gpui::point(px(10.), px(10.)));
    assert_eq!(picture.size, size(px(80.), px(40.)));
    assert_eq!(app.bounds("after").origin.y, px(60.));
}

#[test]
#[should_panic(expected = "images from the web are not in the alpha")]
fn an_image_from_the_web_says_that_it_is_not_in_the_alpha() {
    let _ = image("https://example.com/cat.png", "A cat");
}
