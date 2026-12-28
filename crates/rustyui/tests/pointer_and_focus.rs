//! What the pointer, a finger and the keyboard leave behind in how widgets look, and what moves.

use gpui::{Hsla, Modifiers, MouseExitEvent, Pixels, Point, TouchEvent, TouchId, TouchPhase, px};
use rustyui::{prelude::*, testing, testing::TestApp};
use std::time::Duration;

fn point_at(app: &mut TestApp, position: Point<Pixels>) {
    app.context()
        .simulate_mouse_move(position, None, Modifiers::none());
    app.context().run_until_parked();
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

/// The colours of the lines around the one box that has any: top, right, bottom, left. GPUI draws
/// each as the box in one colour, cut to the line.
fn lines(app: &mut TestApp) -> [Option<Hsla>; 4] {
    let quads = app.context().update(|window, _| window.painted_quads());
    let mut lines = [None; 4];
    for quad in quads.iter().filter(|it| !it.border_color.is_transparent()) {
        let (line, middle) = (quad.content_mask.bounds, quad.bounds.center());
        let is_side = [
            line.bottom() < middle.y,
            line.left() > middle.x,
            line.top() > middle.y,
            line.right() < middle.x,
        ];
        let side = is_side.iter().position(|is| *is);
        lines[side.expect("a line is at one side")] = Some(quad.border_color);
    }
    lines
}

fn color(hex: u32) -> Option<Hsla> {
    Some(gpui::rgb(hex).into())
}

fn card() -> impl View {
    column((
        text("Box").width(100).hover(|it| it.width(200)),
        column(text("Child").width(100).group_hover(|it| it.width(200))).group(),
        button("Save").width(100).hover(|it| it.width(200)),
    ))
    .align(Align::Start)
}

/// Bug (M1): the pointer leaves the window in one jump, and the look under it comes back in the
/// next drawing, because the last place of the pointer is still over the widget.
#[test]
fn a_look_goes_when_the_pointer_leaves_the_window_and_comes_back_with_it() {
    let mut app = testing::open(card);
    for name in ["Box", "Child", "Save"] {
        app.hover(name);
        assert_eq!(width(&mut app, name), px(200.), "{name}");
        app.context().simulate_event(MouseExitEvent::default());
        for _ in 0..3 {
            app.advance(Duration::ZERO);
            assert_eq!(width(&mut app, name), px(100.), "{name}");
        }
        app.hover(name);
        assert_eq!(width(&mut app, name), px(200.), "{name}");
    }
}

fn controls() -> impl View {
    let (on, choice, open) = (use_state(false), use_state(1), use_state(0));
    let parts = (tab("One", || text("First")), tab("Two", || text("Second")));
    column((
        // Where the pointer is at first.
        text("Top"),
        button("Save"),
        link("Docs", "https://example.com"),
        checkbox("Agree", on),
        select("Size", choice, [(1, "Small"), (2, "Large")]),
        radio_group("Plan", choice, [(1, "Free"), (2, "Paid")]),
        tabs("Parts", open, parts),
    ))
    .align(Align::Start)
    .gap(8)
}

/// Bug: the tint that a control has by itself stays when the pointer leaves the window in one jump.
#[test]
fn the_tint_of_a_control_goes_when_the_pointer_leaves_the_window_and_comes_back_with_it() {
    let mut app = testing::open(controls);
    let fills = |app: &mut TestApp| {
        app.advance(Duration::ZERO);
        let quads = app.context().update(|window, _| window.painted_quads());
        quads.iter().map(|it| it.background).collect::<Vec<_>>()
    };
    let rest = fills(&mut app);
    for name in ["Save", "Docs", "Agree", "Size", "Paid", "Two"] {
        app.hover(name);
        let hovered = fills(&mut app);
        assert_ne!(hovered, rest, "{name}");
        app.context().simulate_event(MouseExitEvent::default());
        assert_eq!(fills(&mut app), rest, "{name}");
        app.hover(name);
        assert_eq!(fills(&mut app), hovered, "{name}");
        app.context().simulate_event(MouseExitEvent::default());
    }
}

/// Bug (M8): the look under the pointer stays after a tap, where no pointer is.
#[test]
fn a_finger_leaves_no_hover_look() {
    let mut app = testing::open(card);
    for name in ["Box", "Child"] {
        let position = app.bounds(name).center();
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            app.context().simulate_event(TouchEvent {
                id: TouchId(1),
                phase,
                position,
                predicted_position: None,
                force: None,
            });
            app.advance(Duration::ZERO);
        }
        assert_eq!(width(&mut app, name), px(100.), "{name}");
    }
}

fn moving_away() -> impl View {
    let lifted = |it: Look| it.top(-10);
    column((
        text("Own").height(40).hover(lifted),
        text("Slow").height(40).hover(lifted).transition(100),
        column(text("Lid").height(40).group_hover(|it| it.height(10))).group(),
    ))
    .align(Align::Start)
    .padding(20)
}

/// Bug (M6): a look that takes the widget away from a pointer that stands still goes on and off
/// without an end.
#[test]
fn a_look_that_moves_away_from_a_still_pointer_comes_to_rest() {
    for name in ["Own", "Slow", "Lid"] {
        let mut app = testing::open(moving_away);
        let bounds = app.bounds(name);
        point_at(
            &mut app,
            gpui::point(bounds.center().x, bounds.bottom() - px(2.)),
        );
        for _ in 0..12 {
            app.advance(Duration::from_millis(50));
        }
        assert!(!asks_for_frames(&mut app), "{name}");
        // It still follows the pointer.
        point_at(&mut app, bounds.center() - gpui::point(px(0.), px(15.)));
        assert_ne!(app.bounds(name), bounds, "{name}");
    }
}

fn steps() -> impl View {
    let focused = |it: Look| it.width(200);
    column((
        button("One").width(100).focus_visible(focused),
        button("Two").width(100).focus_visible(focused),
        text("Away").padding(20),
    ))
    .align(Align::Start)
}

/// Bug (D-C, BH-01): the first move of the mouse takes away what shows where the keyboard is.
#[test]
fn what_shows_the_keyboard_stays_until_a_press() {
    let mut app = testing::open(steps);
    app.press("tab");
    assert_eq!(width(&mut app, "One"), px(200.));
    app.hover("Away");
    assert_eq!(width(&mut app, "One"), px(200.));
    app.press("tab");
    app.hover("One");
    assert_eq!(width(&mut app, "One"), px(100.));
    assert_eq!(width(&mut app, "Two"), px(200.));
    app.click("Away");
    assert_eq!(width(&mut app, "Two"), px(100.));
    // Focus that a press brings shows nothing.
    app.click("One");
    assert_eq!(width(&mut app, "One"), px(100.));
}

const GREY: u32 = 0x808080;
const BLUE: u32 = 0x0000ff;
const RED: u32 = 0xff0000;

/// Bugs (K7): one side in a look colours all sides; `border` in a look leaves a side its colour.
#[test]
fn a_look_colours_the_sides_it_names() {
    let mut app = testing::open(|| {
        column(())
            .height(50)
            .border(1, GREY)
            .look(look().border_left(2, BLUE))
    });
    let grey = color(GREY);
    assert_eq!(lines(&mut app), [grey, grey, grey, color(BLUE)]);

    let mut app = testing::open(|| {
        column(())
            .height(50)
            .border_top(1, RED)
            .border_bottom(1, BLUE)
            .look(look().border(1, GREY))
    });
    assert_eq!(lines(&mut app), [grey; 4]);
}

fn two_sides() -> impl View {
    column((
        text("Bottom")
            .border_left(4, GREY)
            .border_bottom(1, RED)
            .hover(|it| it.border_bottom(1, BLUE)),
        text("Away").padding(20),
    ))
}

fn all_sides() -> impl View {
    column((
        text("Bottom")
            .border_left(4, GREY)
            .border_bottom(1, RED)
            .hover(|it| it.border_color(BLUE)),
        text("Away").padding(20),
    ))
}

fn native_side() -> impl View {
    column((
        pressable("Bottom", text("Inside"))
            .radius(0)
            .border_bottom(1, RED)
            .hover(|it| it.border_bottom(1, BLUE)),
        text("Away").padding(20),
    ))
}

/// Bug (M5): the colour of a side in a hover look colours another side, and the side keeps its own.
#[test]
fn a_hover_look_colours_the_sides_it_names() {
    let (grey, red, blue) = (color(GREY), color(RED), color(BLUE));
    let mut app = testing::open(two_sides);
    app.hover("Away");
    assert_eq!(lines(&mut app), [None, None, red, grey]);
    app.hover("Bottom");
    assert_eq!(lines(&mut app), [None, None, blue, grey]);

    let mut app = testing::open(all_sides);
    app.hover("Bottom");
    assert_eq!(lines(&mut app), [None, None, blue, blue]);

    let mut app = testing::open(native_side);
    app.hover("Away");
    assert_eq!(lines(&mut app), [None, None, red, None]);
    app.hover("Bottom");
    assert_eq!(lines(&mut app), [None, None, blue, None]);
}

static OPEN: Atom<bool> = atom(|| false);

fn padded() -> impl View {
    let padding = if OPEN.get() { 20.into() } else { percent(10) };
    let gap = if OPEN.get() { 20.into() } else { percent(10) };
    column((
        column(text("In")).padding(padding).transition(100),
        row((text("Left").width(50), text("Right")))
            .gap(gap)
            .transition(100),
    ))
    .width(400)
}

fn padded_keyframes() -> impl View {
    let grow = keyframes(100)
        .at(0, |it| it.padding(percent(10)))
        .at(100, |it| it.padding(20));
    column(column(text("In")).animate(grow)).width(400)
}

/// Bug (M4): a padding or gap in percent, which cannot move to pixels, moves from or to nothing.
#[test]
fn a_part_of_the_parent_switches_and_does_not_move_from_nothing() {
    let mut app = testing::open(padded);
    let places = |app: &mut TestApp| {
        let gap = app.bounds("Right").left() - app.bounds("Left").right();
        (app.bounds("In").left(), gap)
    };
    let part = (px(40.), px(40.));
    assert_eq!(places(&mut app), part);
    app.change(|| OPEN.set(true));
    for _ in 0..3 {
        assert_eq!(places(&mut app), (px(20.), px(20.)));
        app.advance(Duration::from_millis(50));
    }
    app.change(|| OPEN.set(false));
    for _ in 0..3 {
        assert_eq!(places(&mut app), part);
        app.advance(Duration::from_millis(50));
    }

    let mut app = testing::open(padded_keyframes);
    app.advance(Duration::from_millis(50));
    assert_eq!(app.bounds("In").left(), px(40.));
    app.advance(Duration::from_millis(50));
    assert_eq!(app.bounds("In").left(), px(20.));
}

fn badge_at_the_corner() -> impl View {
    column(column((
        text("Card").height(80).hover(|it| it.height(60)),
        text("Badge")
            .height(20)
            .background(0xff0000)
            .absolute()
            .bottom(0)
            .z_index(1),
    )))
}

/// Bug (V3): a look that brings a raised sibling over a pointer that stands still goes on and off
/// without an end.
#[test]
fn a_look_that_brings_a_sibling_over_a_still_pointer_comes_to_rest() {
    let mut app = testing::open(badge_at_the_corner);
    let height = |app: &mut TestApp| app.bounds("Card").size.height;
    let start = app.bounds("Card").origin;
    point_at(&mut app, start + gpui::point(px(5.), px(50.)));
    for _ in 0..12 {
        app.advance(Duration::from_millis(50));
    }
    assert!(!asks_for_frames(&mut app));
    // It still follows the pointer.
    point_at(&mut app, start + gpui::point(px(5.), px(10.)));
    assert_eq!(height(&mut app), px(60.));
}

fn card_under_a_toast() -> impl View {
    column((
        text("Away").height(300),
        column((
            text("Actions").width(100).group_hover(|it| it.width(200)),
            text("Own").width(100).height(280).hover(|it| it.width(200)),
        ))
        .align(Align::End)
        .group(),
    ))
}

/// Bug (V8): a group look stays off after a toast passed over a pointer that stands still.
#[test]
fn a_group_look_comes_back_when_a_toast_goes() {
    let mut app = testing::open(card_under_a_toast);
    let widths = |app: &mut TestApp| ["Actions", "Own"].map(|name| width(app, name));
    app.change(|| toast("Saved"));
    let toast = app.bounds("Saved").center();
    app.advance(Duration::from_secs(10));
    point_at(&mut app, toast);
    assert_eq!(widths(&mut app), [px(200.); 2]);
    app.change(|| rustyui::prelude::toast("Again"));
    app.advance(Duration::ZERO);
    assert_eq!(widths(&mut app), [px(100.); 2]);
    app.advance(Duration::from_secs(10));
    app.advance(Duration::ZERO);
    assert_eq!(widths(&mut app), [px(200.); 2]);
    assert!(!asks_for_frames(&mut app));
}

fn padded_scroll() -> impl View {
    let area = |name| scroll(text(name)).height(100).padding(16);
    column((
        area("Plain").hover(|it| it.padding(24)),
        area("Slow").hover(|it| it.padding(24)).transition(100),
        text("Away"),
    ))
}

/// Bug (V6): the padding in a hover look of a scroll came on top of its own padding.
#[test]
fn a_hover_look_sets_the_padding_of_a_scroll() {
    let mut app = testing::open(padded_scroll);
    for name in ["Plain", "Slow"] {
        app.hover("Away");
        app.advance(Duration::from_millis(200));
        assert_eq!(app.bounds(name).left(), px(16.), "{name}");
        app.hover(name);
        app.advance(Duration::from_millis(200));
        app.advance(Duration::ZERO);
        assert_eq!(app.bounds(name).left(), px(24.), "{name}");
    }
}
