//! Stacks and scrolling.

use gpui::{Pixels, px};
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

fn top(app: &mut testing::TestApp, name: &str) -> Pixels {
    app.bounds(name).origin.y
}

#[test]
fn scroll_keeps_its_position_when_the_content_redraws() {
    let mut app = testing::open(long_page);
    let start = top(&mut app, "Item 3");
    app.scroll("Item 1", 40.);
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

#[widget]
fn readable_page() -> impl View {
    column((
        scroll(text("Short")).height(60),
        button("Before"),
        scroll(each(0..40, |n| *n, |n| text(("Line ", n)))).height(100),
    ))
}

// Bug: what is below the edge of a scroll with nothing to focus cannot be reached by keyboard.
#[test]
fn a_scroll_that_overflows_takes_the_keyboard_and_scrolls_with_keys() {
    let mut app = testing::open(readable_page);
    app.press("tab");
    assert_eq!(app.focused().unwrap().name, "Before", "Short fits");

    let (start, fourth) = (top(&mut app, "Line 0"), top(&mut app, "Line 4"));
    app.press("tab down");
    assert_eq!(fourth - top(&mut app, "Line 4"), px(40.));
    app.press("pagedown");
    assert!(!app.sees("Line 4"));
    app.press("end");
    assert!(app.sees("Line 39"));
    app.press("pageup up");
    assert!(!app.sees("Line 39"));
    app.press("home");
    assert_eq!(top(&mut app, "Line 0"), start);
}

#[widget]
fn buttons_between() -> impl View {
    column((
        button("Before"),
        scroll(each(0..20, |n| *n, |n| button(("Item ", n)))).height(100),
    ))
}

// Bug: a scroll with controls in it becomes one more stop for Tab on the way in or out.
#[test]
fn tab_does_not_stop_at_a_scroll_with_controls_in_it() {
    let mut app = testing::open(buttons_between);
    app.press("tab tab");
    assert_eq!(app.focused().unwrap().name, "Item 0");
    app.press("shift-tab");
    assert_eq!(app.focused().unwrap().name, "Before");

    // The controls do not use the arrows, so they still scroll.
    app.press("tab");
    let start = top(&mut app, "Item 1");
    app.press("down");
    assert!(top(&mut app, "Item 1") < start);
}

#[widget]
fn wide_in_tall() -> impl View {
    scroll((
        scroll(row(each(0..30, |n| *n, |n| text(("Card ", n))))).horizontal(),
        each(0..40, |n| *n, |n| text(("Line ", n))),
    ))
    .height(100)
}

// Bug: turning the wheel to read down a page also pushes a horizontal scroll in it sideways.
#[test]
fn the_wheel_scrolls_a_page_and_not_the_horizontal_scroll_in_it() {
    let mut app = testing::open(wide_in_tall);
    let start = app.bounds("Card 3").origin;
    app.scroll("Card 3", 10.);
    let after = app.bounds("Card 3").origin;
    assert_eq!(after.x, start.x);
    assert_eq!(start.y - after.y, px(10.));
}

#[widget]
fn scroll_below_the_edge() -> impl View {
    scroll((
        each(0..10, |n| *n, |n| text(("Line ", n))),
        scroll(each(0..20, |n| *n, |n| text(("Inner ", n)))).height(50),
    ))
    .height(100)
}

// Bug: Tab moves to a scroll that is below the edge of its page, and the page stays where it is.
#[test]
fn a_scroll_that_takes_the_keyboard_comes_into_view() {
    let mut app = testing::open(scroll_below_the_edge);
    app.press("tab");
    assert!(app.sees("Inner 0"), "{:?}", app.tree());
}

fn cards() -> impl View {
    scroll(row(each(0..30, |n| *n, |n| text(("Card ", n))))).horizontal()
}

#[widget]
fn wide_in_list() -> impl View {
    list(0..40, |n| *n, |n| column((text(("Row ", n)), cards()))).height(100)
}

#[widget]
fn wide_in_dialog() -> impl View {
    let lines = each(0..60, |n| *n, |n| text(("Line ", n)));
    dialog(use_state(true), "Cards", (cards(), lines))
}

// Bug: a sideways scroll in a list or in a dialog took the wheel, and the list stopped at it.
#[test]
fn the_wheel_passes_a_horizontal_scroll_in_a_list_and_in_a_dialog() {
    for page in [|| wide_in_list().view(), || wide_in_dialog().view()] {
        let mut app = testing::open(page);
        let start = app.bounds("Card 3").origin;
        app.scroll("Card 3", 10.);
        let after = app.bounds("Card 3").origin;
        assert_eq!((after.x, start.y - after.y), (start.x, px(10.)));
    }
}

#[widget]
fn field_in_wide() -> impl View {
    let name = use_state("abcdef".to_string());
    scroll((text_field("Name", name), cards())).horizontal()
}

// Bug: Right at the end of the text moved the field away under the caret.
#[test]
fn the_arrows_of_a_text_field_do_not_scroll_what_is_around_it() {
    let mut app = testing::open(field_in_wide);
    app.click("Name");
    app.press("end");
    let start = app.bounds("Name").origin;
    app.press("right right");
    assert_eq!(app.bounds("Name").origin, start);
}
