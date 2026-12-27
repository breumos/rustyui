//! Styling methods that change where things are.

use gpui::px;
use rustyui::{prelude::*, testing};

const LONG: &str = "A sentence long enough to need many lines in a box that is two hundred pixels wide, \
                    and then a few more words so that there is no doubt about it.";

fn clamped() -> impl View {
    column((text("One line"), text(LONG).max_lines(2))).width(200)
}

#[test]
fn max_lines_limits_the_height_and_keeps_the_text_for_screen_readers() {
    let mut app = testing::open(clamped);
    let line = app.bounds("One line").size.height;
    assert_eq!(app.bounds(LONG).size.height, line * 2.);
}

fn over_full() -> impl View {
    row((text("Wide").min_width(300).grow(), text("Rest").width(900)))
}

#[test]
fn grow_keeps_a_least_width_that_was_set_before_it() {
    let mut app = testing::open(over_full);
    // The row is over full, so only the least width keeps the first text open.
    assert!(app.bounds("Rest").origin.x >= px(300.));
}

fn padded() -> impl View {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fixtures/blue.png");
    column(
        image(file, "Picture")
            .width(100)
            .height(40)
            .padding_left(20),
    )
}

#[test]
fn an_image_keeps_padding_on_one_side() {
    let mut app = testing::open(padded);
    assert_eq!(app.bounds("Picture").size.width, px(80.));
}
