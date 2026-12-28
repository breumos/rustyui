//! Sizes, grid, images and containers, from the review.

use gpui::px;
use rustyui::{prelude::*, testing};

const PICTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fixtures/blue.png");

#[widget]
fn grid_by_line_and_span() -> impl View {
    grid((
        text("Both").column_start(2).column_span(2),
        text("Looks").column_span(2).look(look().row_start(2)),
    ))
    .columns(4)
    .width(400)
}

// Bug: a grid item with a start line and a span lost the start, and a look that sets the row
// replaced the span.
#[test]
fn a_grid_item_keeps_its_start_and_its_span() {
    let mut app = testing::open(grid_by_line_and_span);
    let both = app.bounds("Both");
    assert_eq!(both.origin.x - app.bounds("Looks").origin.x, px(100.));
    assert_eq!(both.size.width, px(200.));
    assert_eq!(app.bounds("Looks").size.width, px(200.));
}

#[widget]
fn sideways_in_a_container() -> impl View {
    scroll((
        container(|_| {
            column((scroll(row(each(0..30, |n| *n, |n| text(("Card ", n))))).horizontal(),))
        })
        .height(60),
        each(0..40, |n| *n, |n| text(("Line ", n))),
    ))
    .height(100)
}

// Bug: a sideways scroll in a container took the wheel from the page around it.
#[test]
fn the_wheel_passes_a_horizontal_scroll_in_a_container() {
    let mut app = testing::open(sideways_in_a_container);
    let start = app.bounds("Card 3").origin;
    app.scroll("Card 3", 10.);
    let after = app.bounds("Card 3").origin;
    assert_eq!((after.x, start.y - after.y), (start.x, px(10.)));
}

#[widget]
fn capped_list() -> impl View {
    list(0..3, |n| *n, |n| text(("Row ", n)))
        .label("List")
        .width(FULL)
        .max_width(600)
        .height(100)
}

// Bug: a list with a width of FULL ignored its largest width.
#[test]
fn a_list_keeps_to_its_largest_width() {
    let mut app = testing::open(capped_list);
    assert_eq!(app.bounds("List").size.width, px(600.));
}

#[widget]
fn square_photo() -> impl View {
    image(PICTURE, "Photo")
        .width(200)
        .aspect_ratio(1)
        .border(1, 0x000000)
}

// Bug: an image with a border lost its aspect ratio, and was 198 by 99 in a box of 200 by 200.
#[test]
fn a_bordered_image_keeps_its_aspect_ratio() {
    let mut app = testing::open(square_photo);
    let photo = app.bounds("Photo");
    assert_eq!(photo.size.width, photo.size.height);
}

#[widget]
fn absolute_in_a_scroll() -> impl View {
    scroll((
        text("First"),
        image(PICTURE, "Floating").absolute().top(5).left(5),
        text("Tag").absolute().top(5).left(5),
        text("Second"),
    ))
    .gap(10)
    .height(200)
}

// Bug: an image placed with `absolute` directly in a scroll stood in the wrong place, and left a
// gap in the flow.
#[test]
fn an_absolute_image_in_a_scroll_takes_no_room() {
    let mut app = testing::open(absolute_in_a_scroll);
    let first = app.bounds("First");
    let second = app.bounds("Second");
    assert_eq!(second.origin.y, first.bottom() + px(10.));
    let floating = app.bounds("Floating");
    assert_eq!(floating.origin, app.bounds("Tag").origin);
}

#[widget]
fn grown_with_a_basis() -> impl View {
    row((
        text("A").basis(200).grow(),
        text("B").grow().basis(100),
        text("C").basis(100).grow(),
    ))
    .width(500)
}

// Bug: `grow` after `basis` took the basis back, so every grower started from nothing.
#[test]
fn grow_keeps_the_basis_that_was_set() {
    let mut app = testing::open(grown_with_a_basis);
    // 100 free in 500: 200, 100 and 100 before the share.
    let a = app.bounds("A").size.width;
    let b = app.bounds("B").size.width;
    assert!((a - b - px(100.)).abs() < px(1.), "{a:?} and {b:?}");
}
