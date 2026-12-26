//! Stacks and scrolling.

use gpui::{Modifiers, Pixels, ScrollDelta, ScrollEvent, TouchPhase, point, px};
use rustyui::{prelude::*, testing};

#[widget]
fn layers() -> impl View {
    let pressed = use_state("nothing");
    column((
        stack((
            button("Below").on_press(move || pressed.set("below")),
            button("Above").on_press(move || pressed.set("above")),
        )),
        text(f!("Pressed: {pressed}")),
    ))
}

#[test]
fn the_last_layer_of_a_stack_gets_the_press() {
    let mut app = testing::open(layers);
    app.click("Below");
    assert!(app.sees("Pressed: above"));
}

#[widget]
fn long_page() -> impl View {
    let presses = use_state(0);
    column((
        text(f!("Presses: {presses}")),
        scroll(each(
            0..20,
            |n| *n,
            move |n| button(("Item ", n)).on_press(move || presses.update(|p| *p += 1)),
        ))
        .height(100),
    ))
}

fn wheel(app: &mut testing::TestApp, over: &str, down: f32) {
    let position = app.bounds(over).center();
    app.context().simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-down))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        source: Default::default(),
    });
}

fn top(app: &mut testing::TestApp, name: &str) -> Pixels {
    app.bounds(name).origin.y
}

#[test]
fn scroll_keeps_its_position_when_the_content_redraws() {
    let mut app = testing::open(long_page);
    let start = top(&mut app, "Item 3");
    wheel(&mut app, "Item 1", 40.);
    app.change(|| {});
    assert_eq!(start - top(&mut app, "Item 3"), px(40.));
    app.click("Item 3");
    assert!(app.sees("Presses: 1"));
    assert_eq!(start - top(&mut app, "Item 3"), px(40.));
}

#[test]
fn tab_scrolls_a_control_below_the_edge_into_view() {
    let mut app = testing::open(long_page);
    let first = top(&mut app, "Item 0");
    for _ in 0..10 {
        app.press("tab");
    }
    assert_eq!(app.focused().unwrap().name, "Item 9");
    let focused = app.bounds("Item 9");
    assert!(
        focused.origin.y >= first && focused.bottom() <= first + px(100.),
        "Item 9 is at {focused:?}, the view starts at {first} and is 100 high"
    );
}

#[widget]
fn small_layer() -> impl View {
    let pressed = use_state("nothing");
    column((
        stack((
            button("A much wider button below").on_press(move || pressed.set("below")),
            button("Up").on_press(move || pressed.set("above")),
        )),
        text(f!("Pressed: {pressed}")),
    ))
}

#[test]
fn a_layer_of_a_stack_only_takes_the_presses_on_what_it_shows() {
    let mut app = testing::open(small_layer);
    let below = app.bounds("A much wider button below");
    app.click_at(f32::from(below.right()) - 4., f32::from(below.center().y));
    assert!(app.sees("Pressed: below"));
    app.click("Up");
    assert!(app.sees("Pressed: above"));
}
