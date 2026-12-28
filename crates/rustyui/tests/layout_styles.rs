//! The layout styles: layers, grids, containers, and what is placed by hand.

use gpui::{Pixels, px};
use rustyui::{prelude::*, testing};

fn pressed_line(pressed: State<&'static str>) -> impl View {
    text(f!("Pressed: {pressed}"))
}

#[widget]
fn raised_cover() -> impl View {
    let pressed = use_state("nothing");
    column((
        // The cover comes first, so without a z index the button after it would be on top.
        stack((
            pressable("Cover", text("cover"))
                .absolute()
                .top(0)
                .left(0)
                .width(200)
                .height(100)
                .z_index(5)
                .on_press(move || pressed.set("cover")),
            button("Below").on_press(move || pressed.set("below")),
        ))
        .width(200)
        .height(100),
        pressed_line(pressed),
    ))
}

#[test]
fn a_raised_pressable_blocks_the_button_under_it() {
    let mut app = testing::open(raised_cover);
    app.click("Below");
    assert!(app.sees("Pressed: cover"));
}

#[widget]
fn counter() -> impl View {
    let count = use_state(0);
    button(f!("Count {count}")).on_press(move || count.update(|c| *c += 1))
}

#[widget]
fn in_container() -> impl View {
    let other = use_state(0);
    column((
        button(f!("Other {other}")).on_press(move || other.update(|c| *c += 1)),
        container(|size| {
            column((
                counter(),
                text(format!("Room {}x{}", size.width, size.height)),
            ))
        })
        .width(300)
        .height(120),
    ))
}

#[test]
fn a_container_gives_its_room_and_keeps_the_state_inside() {
    let mut app = testing::open(in_container);
    assert!(app.sees("Room 300x120"));
    app.click("Count 0");
    app.click("Other 0");
    assert!(app.sees("Count 1"), "{}", app.tree().len());
    assert!(app.sees("Other 1"));
}

#[widget]
fn in_grid() -> impl View {
    column((grid((
        column((counter(),)).column_span(2),
        text("B"),
        text("C"),
        text("D").column_start(2),
    ))
    .columns(2)
    .gap(10)
    .width(210),))
}

#[test]
fn grid_children_share_columns_and_keep_their_state() {
    let mut app = testing::open(in_grid);
    let wide = app.bounds("Count 0");
    let b = app.bounds("B");
    let c = app.bounds("C");
    let d = app.bounds("D");
    assert_eq!(b.origin.x, wide.origin.x);
    assert_eq!(c.origin.x, wide.origin.x + px(110.));
    assert_eq!(c.origin.y, b.origin.y);
    assert_eq!(d.origin.x, c.origin.x);
    assert!(d.origin.y > c.origin.y);
    app.click("Count 0");
    assert!(app.sees("Count 1"));
}

fn x_of(app: &mut testing::TestApp, name: &str) -> Pixels {
    app.bounds(name).origin.x
}

fn spread(justify: Justify) -> impl View {
    row((text("A"), text("B"), text("C")))
        .width(300)
        .justify(justify)
}

fn at_start() -> impl View {
    spread(Justify::Start)
}

fn evenly() -> impl View {
    spread(Justify::Evenly)
}

fn around() -> impl View {
    spread(Justify::Around)
}

/// The left edge of A, the room between A and B, and the width of A.
fn measure<V: View + 'static>(root: fn() -> V) -> (Pixels, Pixels, Pixels) {
    let mut app = testing::open(root);
    let a = app.bounds("A");
    let b = x_of(&mut app, "B");
    (a.origin.x, b - a.origin.x - a.size.width, a.size.width)
}

#[test]
fn evenly_and_around_leave_room_between_and_at_the_edges() {
    let (origin, _, width) = measure(at_start);
    let room = px(300.) - width * 3.;

    // Evenly: the same room before A, between and after.
    let (a, between, _) = measure(evenly);
    assert!((between - room / 4.).abs() < px(1.), "between {between:?}");
    assert!((a - origin - room / 4.).abs() < px(1.), "edge {a:?}");

    // Around: half of that room at each edge.
    let (a, between, _) = measure(around);
    assert!((between - room / 3.).abs() < px(1.), "between {between:?}");
    assert!((a - origin - room / 6.).abs() < px(1.), "edge {a:?}");
}

#[widget]
fn by_hand() -> impl View {
    column((
        // 300 wide: the first takes one share, the second two.
        row((
            text("Share1").grow_by(1).basis(0),
            text("Share2").grow_by(2).basis(0),
        ))
        .width(300),
        row((text("Tall").height(60), text("Self").align_self(Align::End))).height(60),
        // Placed from the corner of the box that holds it.
        column((text("Placed").absolute().right(5).bottom(7),))
            .width(200)
            .height(100),
        // What is wider than the box is cut off, and cannot be pressed there.
        row((button("Cut").width(400),)).width(50).overflow_hidden(),
        text("Ratio").width(80).aspect_ratio(2),
    ))
}

#[test]
fn sizes_and_places_set_by_hand_show_in_the_bounds() {
    let mut app = testing::open(by_hand);
    let one = app.bounds("Share1").size.width;
    let two = app.bounds("Share2").size.width;
    assert!((two - one * 2.).abs() < px(1.), "{one:?} and {two:?}");

    let tall = app.bounds("Tall");
    assert_eq!(app.bounds("Self").bottom(), tall.bottom());

    let placed = app.bounds("Placed");
    let cut = app.bounds("Cut");
    assert_eq!(cut.size.width, px(400.));
    assert!(placed.bottom() < cut.origin.y);

    assert_eq!(app.bounds("Ratio").size.height, px(40.));
}

#[widget]
fn clipped() -> impl View {
    let pressed = use_state(0);
    column((
        row((button("Wide")
            .width(400)
            .on_press(move || pressed.update(|p| *p += 1)),))
        .width(50)
        .overflow_hidden(),
        text(f!("Presses: {pressed}")),
    ))
}

#[test]
fn what_overflow_hidden_cuts_off_cannot_be_pressed() {
    let mut app = testing::open(clipped);
    let wide = app.bounds("Wide");
    app.click_at(
        f32::from(wide.origin.x) + 200.,
        f32::from(wide.origin.y) + 5.,
    );
    assert!(app.sees("Presses: 0"));
    app.click_at(
        f32::from(wide.origin.x) + 10.,
        f32::from(wide.origin.y) + 5.,
    );
    assert!(app.sees("Presses: 1"));
}
