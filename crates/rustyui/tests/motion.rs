//! Values that move: transitions and keyframes. The clock is the one of the test, so none waits.

use gpui::{Hsla, Modifiers, Pixels, Rgba, point, px};
use rustyui::{prelude::*, testing, testing::TestApp};
use std::time::Duration;

const PICTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fixtures/blue.png");

fn after(app: &mut TestApp, milliseconds: u64) {
    app.advance(Duration::from_millis(milliseconds));
}

fn width(app: &mut TestApp, name: &str) -> Pixels {
    app.bounds(name).size.width
}

/// Whether another drawing is due, though nothing happened.
fn asks_for_frames(app: &mut TestApp) -> bool {
    let asked = app
        .context()
        .update(|window, cx| window.simulate_next_frame(cx));
    app.context().run_until_parked();
    asked > 0
}

/// The colours of the boxes that are drawn, as whole parts of 255.
fn fills(app: &mut TestApp) -> Vec<[u32; 4]> {
    let quads = app.context().update(|window, _| window.painted_quads());
    let solid = |color: Hsla| {
        let Rgba { r, g, b, a } = color.into();
        [r, g, b, a].map(|part| (part * 255.).round() as u32)
    };
    let fills = quads.iter().filter_map(|quad| quad.background.as_solid());
    fills.map(solid).collect()
}

fn linear(milliseconds: u32) -> rustyui::Motion {
    motion(milliseconds).ease(Ease::Linear)
}

static WIDTH: Atom<i32> = atom(|| 100);

fn resized() -> impl View {
    column((
        text("Box").width(WIDTH.get()).transition(linear(100)),
        text("Other").width(WIDTH.get()),
    ))
    .align(Align::Start)
}

/// Bugs: the first appearance moves in from nothing; a change on the way jumps to the old end
/// first; frames are asked for without an end.
#[test]
fn a_change_moves_there_from_what_is_on_the_screen() {
    let mut app = testing::open(resized);
    assert_eq!(width(&mut app, "Box"), px(100.));
    assert!(!asks_for_frames(&mut app));

    app.change(|| WIDTH.set(200));
    assert_eq!(width(&mut app, "Box"), px(100.));
    assert_eq!(width(&mut app, "Other"), px(200.));
    after(&mut app, 50);
    assert_eq!(width(&mut app, "Box"), px(150.));

    app.change(|| WIDTH.set(50));
    assert_eq!(width(&mut app, "Box"), px(150.));
    after(&mut app, 50);
    assert_eq!(width(&mut app, "Box"), px(100.));
    after(&mut app, 50);
    assert_eq!(width(&mut app, "Box"), px(50.));
    assert!(!asks_for_frames(&mut app));
}

static ORDER: Atom<Vec<(&'static str, i32)>> = atom(|| vec![("A", 100), ("B", 100)]);

fn in_order() -> impl View {
    column((
        each(
            ORDER.get(),
            |row| row.0,
            |(name, width)| text(name).width(width).transition(linear(100)),
        ),
        image(PICTURE, "One")
            .width(ORDER.get()[0].1)
            .transition(linear(100)),
        image(PICTURE, "Two").width(40).transition(linear(100)),
    ))
    .align(Align::Start)
}

/// Bug: widgets of one kind side by side share where they are on the way, or swap it when their
/// order changes.
#[test]
fn each_widget_keeps_its_own_way_when_the_order_changes() {
    let mut app = testing::open(in_order);
    app.change(|| ORDER.set(vec![("A", 200), ("B", 100)]));
    after(&mut app, 50);
    assert_eq!(width(&mut app, "A"), px(150.));
    assert_eq!(width(&mut app, "B"), px(100.));
    assert_eq!(width(&mut app, "One"), px(150.));
    assert_eq!(width(&mut app, "Two"), px(40.));

    app.change(|| ORDER.set(vec![("B", 100), ("A", 200)]));
    assert_eq!(width(&mut app, "A"), px(150.));
    assert_eq!(width(&mut app, "B"), px(100.));
    after(&mut app, 25);
    assert_eq!(width(&mut app, "A"), px(175.));

    // It leaves on its way, and appears again as new.
    app.change(|| ORDER.set(vec![("B", 100)]));
    after(&mut app, 200);
    assert!(!asks_for_frames(&mut app));
    app.change(|| ORDER.set(vec![("B", 100), ("A", 120)]));
    assert_eq!(width(&mut app, "A"), px(120.));
}

static OPEN: Atom<bool> = atom(|| false);

fn listed() -> impl View {
    let open = OPEN.get();
    let space = if open { 40 } else { 0 };
    row((
        list(
            ["First", "Second"],
            |row| *row,
            move |name| {
                text(name)
                    .width(if open { 200 } else { 100 })
                    .transition(linear(100))
            },
        )
        .gap(space)
        .transition(linear(100))
        .width(300)
        .height(400),
        scroll((text("Top"), text("Bottom")))
            .padding(space)
            .gap(space)
            .transition(linear(100))
            .width(200)
            .height(400),
    ))
}

/// Bugs: a row of a list, which is laid out late, stands still or jumps; the space that a list and
/// a scroll hand to what is inside them switches at once.
#[test]
fn rows_and_the_space_in_a_list_and_a_scroll_move() {
    let mut app = testing::open(listed);
    let first = app.bounds("First");
    let second = app.bounds("Second").origin.y;
    let (top, bottom) = (app.bounds("Top").origin, app.bounds("Bottom").origin.y);
    app.change(|| OPEN.set(true));
    assert_eq!(app.bounds("First"), first);
    assert_eq!(app.bounds("Top").origin, top);
    after(&mut app, 50);
    assert_eq!(width(&mut app, "First"), px(150.));
    assert_eq!(app.bounds("Second").origin.y, second + px(20.));
    assert_eq!(app.bounds("Top").origin, top + point(px(20.), px(20.)));
    assert_eq!(app.bounds("Bottom").origin.y, bottom + px(40.));
    after(&mut app, 50);
    assert_eq!(app.bounds("Second").origin.y, second + px(40.));
    assert_eq!(app.bounds("Bottom").origin.y, bottom + px(80.));
    assert!(!asks_for_frames(&mut app));
}

static PAPER: ColorToken = color_token(0xffffff, 0x000000);

fn paper() -> impl View {
    column(text("Page"))
        .background(PAPER)
        .transition(linear(100))
        .grow()
}

/// Bug: a colour that comes from the theme flashes to its new value.
#[test]
fn a_colour_of_the_theme_moves_when_the_theme_changes() {
    let mut app = testing::open(paper);
    app.change(|| THEME.set(Theme::dark()));
    assert!(fills(&mut app).contains(&[255, 255, 255, 255]));
    after(&mut app, 40);
    assert!(fills(&mut app).contains(&[153, 153, 153, 255]));
    after(&mut app, 60);
    assert!(fills(&mut app).contains(&[0, 0, 0, 255]));
}

fn hovered() -> impl View {
    column((
        text("Away"),
        button("Save")
            .width(100)
            .hover(|it| it.background(0x000000).padding_left(60))
            .transition(linear(100)),
        text("Late")
            .padding_left(0)
            .hover(|it| it.padding_left(40))
            .transition(linear(100).delay(100)),
    ))
    .align(Align::Start)
}

/// Bugs: a look under the pointer switches at once, or its way back starts at the end; a change
/// back while it still waits moves away first.
#[test]
fn looks_under_the_pointer_move_in_and_out_and_wait() {
    let mut app = testing::open(hovered);
    app.hover("Away");
    let rest = width(&mut app, "Late");

    app.hover("Save");
    after(&mut app, 50);
    let halfway = fills(&mut app);
    assert!(!halfway.contains(&[0, 0, 0, 255]));
    after(&mut app, 50);
    assert!(fills(&mut app).contains(&[0, 0, 0, 255]));
    app.hover("Away");
    after(&mut app, 50);
    assert_eq!(fills(&mut app), halfway);
    after(&mut app, 50);

    app.hover("Late");
    after(&mut app, 60);
    assert!(!asks_for_frames(&mut app));
    app.hover("Away");
    after(&mut app, 200);
    assert_eq!(width(&mut app, "Late"), rest);

    // A delay that ends draws by itself.
    app.hover("Late");
    after(&mut app, 100);
    assert_eq!(width(&mut app, "Late"), rest);
    assert!(asks_for_frames(&mut app));
    after(&mut app, 50);
    assert_eq!(width(&mut app, "Late"), rest + px(20.));
    app.context()
        .simulate_mouse_move(point(px(790.), px(590.)), None, Modifiers::none());
}

fn card() -> impl View {
    let size = if OPEN.get() { 40 } else { 20 };
    let own = |name| text(name).transition(linear(100));
    column((text("Plain"), own("Moving"), row(own("Inside"))))
        .size(size)
        .transition(linear(100))
        .align(Align::Start)
}

/// Bug: a text that moves by itself lags behind the text around it, that it takes its size from.
#[test]
fn a_text_that_moves_goes_along_with_the_text_around_it() {
    let mut app = testing::open(card);
    app.change(|| OPEN.set(true));
    for _ in 0..3 {
        after(&mut app, 30);
        let plain = app.bounds("Plain").size.height;
        assert_eq!(app.bounds("Moving").size.height, plain);
        assert_eq!(app.bounds("Inside").size.height, plain);
    }
    after(&mut app, 10);
    assert!(!asks_for_frames(&mut app));
}

fn animated() -> impl View {
    let grow = |time| {
        keyframes(time)
            .at(0, |it| it.width(100))
            .at(50, |it| it.width(200))
            .at(100, |it| it.width(400))
            .ease(Ease::Linear)
    };
    column((
        text("Once").width(50).animate(grow(100)),
        text("Twice")
            .width(50)
            .animate(grow(100).times(2).alternate().delay(100)),
        text("Ever").width(50).animate(grow(100).repeat()),
        text("Back").animate(keyframes(100).at(0, |it| it.width(300)).ease(Ease::Linear)),
    ))
    .align(Align::Start)
}

/// Bugs: a keyframe in the middle is skipped; the last one does not stay; a delay shows the widget
/// before its start; going back does not end at the start.
#[test]
fn keyframes_go_from_one_to_the_next_and_stay_at_the_last() {
    let mut app = testing::open(animated);
    assert_eq!(width(&mut app, "Once"), px(100.));
    assert_eq!(width(&mut app, "Twice"), px(100.));
    after(&mut app, 25);
    assert_eq!(width(&mut app, "Once"), px(150.));
    after(&mut app, 50);
    assert_eq!(width(&mut app, "Once"), px(300.));
    after(&mut app, 50);
    assert_eq!(width(&mut app, "Once"), px(400.));
    assert_eq!(width(&mut app, "Ever"), px(150.));
    assert_eq!(width(&mut app, "Twice"), px(150.));
    after(&mut app, 100);
    assert_eq!(width(&mut app, "Twice"), px(300.));
    after(&mut app, 100);
    assert_eq!(width(&mut app, "Twice"), px(100.));
    assert!(asks_for_frames(&mut app));
}

/// Bug: motion goes on for someone who asked for none, or its end never comes.
#[test]
fn with_less_motion_everything_is_at_its_end() {
    let mut app = testing::open(animated);
    app.context().update(|_, cx| cx.set_reduce_motion(true));
    app.context().run_until_parked();
    assert_eq!(width(&mut app, "Once"), px(400.));
    assert_eq!(width(&mut app, "Twice"), px(100.));
    assert_eq!(width(&mut app, "Ever"), px(50.));
    asks_for_frames(&mut app);
    assert!(!asks_for_frames(&mut app));

    let mut app = testing::open(resized);
    app.context().update(|_, cx| cx.set_reduce_motion(true));
    app.change(|| WIDTH.set(300));
    assert_eq!(width(&mut app, "Box"), px(300.));
    assert!(!asks_for_frames(&mut app));
}
