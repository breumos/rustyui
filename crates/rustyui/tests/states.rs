//! Looks that show at times: under the pointer, pressed, in a group.

use gpui::{Modifiers, MouseButton, point, px};
use rustyui::{prelude::*, testing};

/// The pointer starts at the corner of the window, over whatever is there.
fn away(app: &mut testing::TestApp) {
    app.context()
        .simulate_mouse_move(point(px(790.), px(590.)), None, Modifiers::none());
    app.context().run_until_parked();
}

fn hovered_text() -> impl View {
    column((
        text("Plain"),
        text("Box").padding(4).hover(|it| it.padding(20)),
        text("Below"),
    ))
    .align(Align::Start)
}

#[test]
fn a_hover_look_applies_under_the_pointer_and_leaves_with_it() {
    let mut app = testing::open(hovered_text);
    away(&mut app);
    let rest = app.bounds("Box");
    let below = app.bounds("Below");
    app.hover("Box");
    assert!(app.bounds("Box").size.width > rest.size.width);
    // It grew, so what is below moved. No second look is needed for that.
    assert!(app.bounds("Below").origin.y > below.origin.y);
    app.hover("Plain");
    assert_eq!(app.bounds("Box"), rest);
    assert_eq!(app.bounds("Below"), below);
}

fn pressed_card() -> impl View {
    column(
        pressable("Card", text("Inside"))
            .width(100)
            .active(|it| it.width(150)),
    )
    .align(Align::Start)
}

#[test]
fn an_active_look_applies_while_the_button_is_down_only() {
    let mut app = testing::open(pressed_card);
    away(&mut app);
    let rest = app.bounds("Card");
    let at = rest.center();
    app.hover("Card");
    app.context()
        .simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    app.context().run_until_parked();
    assert_eq!(app.bounds("Card").size.width, px(150.));
    app.context()
        .simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    app.context().run_until_parked();
    assert_eq!(app.bounds("Card").size.width, px(100.));
}

fn grouped() -> impl View {
    column((column((
        row((
            text("Outer child").group_hover(|it| it.padding(10)),
            column((text("Inner child").group_hover(|it| it.padding(10)),))
                .group()
                .padding(8),
        ))
        .gap(30),
        text("Outer edge").padding(30),
    ))
    .group()
    .padding(8),))
    .align(Align::Start)
}

#[test]
fn a_group_look_follows_the_nearest_group() {
    let mut app = testing::open(grouped);
    away(&mut app);
    let (outer, inner) = (app.bounds("Outer child"), app.bounds("Inner child"));
    // Over the outer group only: the outer child changes, the inner one stays.
    app.hover("Outer edge");
    assert!(app.bounds("Outer child").size.width > outer.size.width);
    assert_eq!(app.bounds("Inner child").size, inner.size);
    // Over the inner group, which is in the outer one: both change.
    app.hover("Inner child");
    assert!(app.bounds("Inner child").size.width > inner.size.width);
    assert!(app.bounds("Outer child").size.width > outer.size.width);
}

fn disabled_button() -> impl View {
    column((
        button("Off").disabled(true).hover(|it| it.width(200)),
        button("On").hover(|it| it.width(200)),
    ))
    .align(Align::Start)
}

#[test]
fn a_disabled_button_takes_no_hover_look() {
    let mut app = testing::open(disabled_button);
    away(&mut app);
    let off = app.bounds("Off");
    app.hover("Off");
    assert_eq!(app.bounds("Off"), off);
    app.hover("On");
    assert_eq!(app.bounds("On").size.width, px(200.));
}

#[widget]
fn behind_a_dialog() -> impl View {
    let open = use_state(true);
    column((
        text("Behind").padding(4).hover(|it| it.padding(20)),
        dialog(open, "Over", text("Content")),
    ))
}

#[test]
fn a_dialog_keeps_the_pointer_from_what_is_under_it() {
    let mut app = testing::open(behind_a_dialog);
    away(&mut app);
    assert!(app.sees("Over"));
    let rest = app.bounds("Behind");
    app.hover("Behind");
    assert_eq!(app.bounds("Behind"), rest);
}

fn scrolled() -> impl View {
    row((
        scroll(text("Inside")).width(100).hover(|it| it.width(160)),
        text("After"),
    ))
    .align(Align::Start)
}

#[test]
fn a_scroll_takes_a_hover_look_too() {
    let mut app = testing::open(scrolled);
    away(&mut app);
    let after = app.bounds("After");
    app.hover("Inside");
    assert_eq!(app.bounds("After").origin.x, after.origin.x + px(60.));
    app.hover("After");
    assert_eq!(app.bounds("After").origin.x, after.origin.x);
}
