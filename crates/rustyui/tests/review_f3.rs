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

fn held_sidebars() -> impl View {
    let beside = |name| text(name).width(900);
    column((
        row((
            column(text("1")).width(240).height(FULL),
            beside("Beside a column"),
        )),
        row((
            column(text("2")).shrink(0).basis(240).height(FULL),
            beside("Beside a basis"),
        )),
        row((
            scroll(text("3")).width(240).height(FULL),
            beside("Beside a scroll"),
        ))
        .height(50),
        row((
            pressable("Card", text("4")).width(240).height(FULL),
            beside("Beside a pressable"),
        )),
        row((
            image(PICTURE, "Photo").width(240).height(FULL),
            beside("Beside an image"),
        ))
        .height(50),
    ))
    .width(800)
}

// Bug (V1): a height that is a part of the parent let the parent shrink a width in pixels.
#[test]
fn a_pixel_width_holds_beside_a_part_height() {
    let mut app = testing::open(held_sidebars);
    for name in ["a column", "a basis", "a scroll", "a pressable", "an image"] {
        let beside = app.bounds(&format!("Beside {name}"));
        assert_eq!(beside.left(), px(240.), "{name}");
    }
}

fn halves_with_a_height() -> impl View {
    let half = |name| column(text(name)).width(percent(50)).height(40);
    let photo = |name| image(PICTURE, name).width(percent(50)).height(40);
    column((
        row((half("A"), half("B"))).gap(8),
        row((photo("C"), photo("D"))).gap(8),
    ))
    .width(320)
}

// Bug: a height in pixels kept two halves of a row from making room for the gap between them.
#[test]
fn two_halves_with_a_height_fit_their_row() {
    let mut app = testing::open(halves_with_a_height);
    for (first, last) in [("A", "B"), ("C", "D")] {
        let width = app.bounds(last).right() - app.bounds(first).left();
        assert_eq!(width, px(320.), "{first} and {last}");
    }
}

fn hovered_span() -> impl View {
    grid((
        text("A")
            .column_span(2)
            .hover(|it| it.row_start(1).height(60)),
        text("B"),
    ))
    .columns(4)
    .width(400)
}

// Bug (V4): a hover look that sets the row of a grid item took its span away.
#[test]
fn a_hover_look_keeps_the_span_of_a_grid_item() {
    let mut app = testing::open(hovered_span);
    app.hover("B");
    let rest = app.bounds("A");
    app.hover("A");
    let hovered = app.bounds("A");
    assert!(hovered.size.height > rest.size.height, "the look shows");
    assert_eq!(hovered.size.width, px(200.));
}

fn look_that_grows() -> impl View {
    row((
        text("A").basis(200).look(look().grow()),
        text("B").basis(100).grow(),
    ))
    .width(500)
}

// Bug (V7): `grow` in a look took the basis of the widget back.
#[test]
fn a_look_that_grows_keeps_the_basis() {
    let mut app = testing::open(look_that_grows);
    assert_eq!(app.bounds("A").size.width, px(300.));
}

fn lists_in_pixels() -> impl View {
    let rows = |name| list(0..3, |n| *n, |n| text(("Row ", n))).label(name);
    column((
        rows("Capped").width(300).max_width(percent(50)).height(50),
        row(rows("Narrow").width(300).max_width(percent(50)).height(50)),
        row(rows("Wide").width(100).max_width(percent(50)).height(50)),
    ))
    .width(400)
}

// Bug (V9): a list with a width in pixels ignored a maximum that is a part of its parent.
#[test]
fn a_list_in_pixels_keeps_to_a_part_of_its_parent() {
    let mut app = testing::open(lists_in_pixels);
    for (name, width) in [("Capped", 200.), ("Narrow", 200.), ("Wide", 100.)] {
        assert_eq!(app.bounds(name).size.width, px(width), "{name}");
    }
}

fn scroll_in_a_container() -> impl View {
    let lines = |name| each(0..40, |n| *n, move |n| text((name, n)));
    column((
        container(move |_| scroll(lines("Plain ")).grow()).height(100),
        container(move |_| scroll(lines("Bare "))).height(100),
    ))
}

// Bug (V10): a scroll in a container was as high as its rows, so it did not scroll.
#[test]
fn a_growing_scroll_in_a_container_scrolls() {
    let mut app = testing::open(scroll_in_a_container);
    for name in ["Plain 2", "Bare 2"] {
        let start = app.bounds(name).top();
        app.scroll(name, 20.);
        assert_eq!(start - app.bounds(name).top(), px(20.), "{name}");
    }
}

fn span_taken_back() -> impl View {
    grid((
        text("A"),
        text("B").column_span_full().column_span(2),
        text("C").column_span_full().look(look().column_span(1)),
    ))
    .columns(4)
    .width(400)
}

// Bug (V10): `column_span` after `column_span_full` left the item fixed to the first column.
#[test]
fn a_later_span_takes_the_full_span_back() {
    let mut app = testing::open(span_taken_back);
    assert_eq!(app.bounds("B").left() - app.bounds("A").left(), px(100.));
    assert_eq!(app.bounds("C").left() - app.bounds("A").left(), px(300.));
}
