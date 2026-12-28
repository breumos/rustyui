//! Text that stays on one line, the height of a line, and the border of an image.

use gpui::px;
use rustyui::{prelude::*, testing};

const LONG: &str = "A name that is much longer than the room that it is given in this row";
const PICTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fixtures/blue.png");

fn side_by_side() -> impl View {
    column((
        row((text(LONG).truncate(), text("Side").width(100))).width(300),
        row((
            text("Kept whole and long").nowrap(),
            text("Side").width(100),
        ))
        .width(120),
        row(text(LONG)).width(300),
    ))
}

/// Bug: a text in a row kept its content width, so it never made room for the others.
#[test]
fn truncated_text_gives_way_on_one_line_and_nowrap_text_keeps_its_width() {
    let mut app = testing::open(side_by_side);
    let one_line = app.bounds("Side").size.height;
    let truncated = app.bounds(LONG);
    assert_eq!(truncated.size.height, one_line);
    assert!(truncated.size.width <= px(200.));
    let kept = app.bounds("Kept whole and long");
    assert_eq!(kept.size.height, one_line);
    assert!(kept.size.width > px(120.));
}

#[widget]
fn toggled() -> impl View {
    let short = use_state(false);
    column((
        button("Shorten").on_press(move || short.set(true)),
        row({
            let it = text(LONG);
            if short.get() { it.truncate() } else { it }
        })
        .width(150),
    ))
}

/// Bug: lines that were measured before a style changed were kept.
#[test]
fn a_style_set_later_changes_the_lines_of_a_text() {
    let mut app = testing::open(toggled);
    let wrapped = app.bounds(LONG).size.height;
    app.click("Shorten");
    assert!(app.bounds(LONG).size.height < wrapped);
}

const SPACIOUS: &str = "Spacious paragraph of words that wrap in the room";
const PLAIN: &str = "Plain paragraph of words that wrap in the room";

fn spaced() -> impl View {
    column((
        text("Tight").line_height(1.),
        text("Loose").line_height(3.),
        text(SPACIOUS).line_height(2.).width(120),
        text(PLAIN).width(120),
    ))
}

#[test]
fn line_height_is_times_the_size_and_a_wrapped_text_is_as_high_as_its_lines() {
    let mut app = testing::open(spaced);
    let tight = app.bounds("Tight").size.height;
    assert_eq!(app.bounds("Loose").size.height, tight * 3.);
    let spacious = app.bounds(SPACIOUS).size.height;
    assert!(spacious >= tight * 4.);
    // Whole lines of twice the size.
    assert_eq!((spacious / (tight * 2.)).fract(), 0.);
    assert!(spacious > app.bounds(PLAIN).size.height);
}

fn bordered() -> impl View {
    column(image(PICTURE, "Bordered").width(100).border(4, 0x000000))
}

/// Bug: GPUI draws the border over the image when there is no padding, so it hid the edge.
#[test]
fn an_image_stays_inside_its_border_without_padding() {
    let mut app = testing::open(bordered);
    assert_eq!(app.bounds("Bordered").size.width, px(92.));
}
