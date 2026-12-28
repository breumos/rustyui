//! `z_index`: which of the children of one parent is on top.

use gpui::{Modifiers, point, px};
use rustyui::{prelude::*, testing};
use std::time::Duration;

/// The pointer starts at the corner of the window, over whatever is there.
fn away(app: &mut testing::TestApp) {
    app.context()
        .simulate_mouse_move(point(px(790.), px(590.)), None, Modifiers::none());
    app.context().run_until_parked();
}

/// Clicks where `name` is, also when it does not show there.
fn click_where(app: &mut testing::TestApp, name: &str) {
    let at = app.bounds(name).center();
    app.click_at(at.x.into(), at.y.into());
}

#[widget]
fn scrolled_badge() -> impl View {
    let pressed = use_state("nothing");
    column((
        text(f!("Pressed: {pressed}")).height(100),
        scroll((
            pressable("Badge", text("new"))
                .absolute()
                .top(0)
                .z_index(1)
                .on_press(move || pressed.set("badge")),
            each(0..40, |n| *n, |n| text(("Line ", n))),
        ))
        .height(100),
    ))
}

// Bug: a raised element was drawn outside the scroll it is in, and took clicks there.
#[test]
fn a_raised_badge_that_is_scrolled_away_takes_no_click() {
    let mut app = testing::open(scrolled_badge);
    click_where(&mut app, "Badge");
    assert!(app.sees("Pressed: badge"));

    let mut app = testing::open(scrolled_badge);
    let at = app.bounds("Badge").center();
    app.scroll("Line 2", 40.);
    app.click_at(at.x.into(), f32::from(at.y) - 40.);
    assert!(app.sees("Pressed: nothing"));
}

#[widget]
fn badge_in_a_pressable() -> impl View {
    let pressed = use_state("nothing");
    column((
        pressable(
            "Card",
            column((text("Badge").background(0xff0000).z_index(1), text("Title"))),
        )
        .on_press(move || pressed.set("card")),
        text(f!("Pressed: {pressed}")),
    ))
    .align(Align::Start)
}

// Bug: a raised badge kept the click from the pressable it is in.
#[test]
fn a_click_on_a_raised_badge_presses_what_it_is_in() {
    let mut app = testing::open(badge_in_a_pressable);
    click_where(&mut app, "Badge");
    assert!(app.sees("Pressed: card"));
}

fn raised_help() -> impl View {
    column(tooltip("Help", text("Raised").z_index(1))).align(Align::Start)
}

// Bug: a tooltip did not find what it belongs to when that was raised.
#[test]
fn a_raised_text_shows_its_tooltip() {
    let mut app = testing::open(raised_help);
    away(&mut app);
    app.hover("Raised");
    app.advance(Duration::from_secs(2));
    assert!(app.sees("Help"));
}

fn raised_in_a_group() -> impl View {
    column(
        column((
            text("Plain"),
            text("Raised").z_index(1).group_hover(|it| it.padding(20)),
        ))
        .align(Align::Start)
        .group(),
    )
    .align(Align::Start)
}

// Bug: a raised element was in no group, so its group looks never showed.
#[test]
fn a_raised_child_follows_its_group() {
    let mut app = testing::open(raised_in_a_group);
    away(&mut app);
    let rest = app.bounds("Raised").size;
    app.hover("Plain");
    assert!(app.bounds("Raised").size.width > rest.width);
    app.hover("Raised");
    assert!(app.bounds("Raised").size.width > rest.width);
}

#[widget]
fn indexes_at_two_levels() -> impl View {
    let pressed = use_state("nothing");
    let named =
        move |name: &'static str| pressable(name, text(name)).on_press(move || pressed.set(name));
    column((
        column(named("Low").z_index(1))
            .background(0xffffff)
            .z_index(5),
        stack((
            column(named("High").z_index(5)).z_index(1),
            named("Middle").z_index(3),
        )),
        text(f!("Pressed: {pressed}")),
    ))
}

// Bug: an index was compared with that of the parent and of what is around it, so a child could be
// under its own parent, or above what covers its parent.
#[test]
fn an_index_counts_among_the_children_of_one_parent_only() {
    let mut app = testing::open(indexes_at_two_levels);
    app.click("Low");
    assert!(app.sees("Pressed: Low"));
    app.click("High");
    assert!(app.sees("Pressed: Middle"));
}

#[widget]
fn nested_twelve() -> impl View {
    let pressed = use_state(false);
    let innermost = button("Innermost").on_press(move || pressed.set(true));
    let boxes = (0..12).fold(innermost.view(), |inner, _| column(inner).z_index(1).view());
    column((boxes, text(f!("Pressed: {pressed}"))))
}

// Bug: more than a few raised elements in each other crashed.
#[test]
fn raised_boxes_nest_without_a_limit() {
    let mut app = testing::open(nested_twelve);
    app.click("Innermost");
    assert!(app.sees("Pressed: true"));
}

/// The names that Tab goes through, from the start.
fn tabbed(app: &mut testing::TestApp, times: usize) -> Vec<String> {
    let step = |_| {
        app.press("tab");
        app.focused_name().unwrap_or_default()
    };
    (0..times).map(step).collect()
}

fn raised_controls() -> impl View {
    column((
        button("One"),
        row((column(button("Two")).z_index(2), button("Three"))),
        button("Four"),
        stack((column(button("Five")).z_index(1), text("over"))).height(40),
        button("Six"),
    ))
}

// Bug: Tab came to a raised control last, and not where it is written.
#[test]
fn tab_goes_through_raised_controls_in_the_written_order() {
    let mut app = testing::open(raised_controls);
    let names = ["One", "Two", "Three", "Four", "Five", "Six", "One"];
    assert_eq!(tabbed(&mut app, 7), names);
}

fn raised_in_rows() -> impl View {
    column((
        button("Before"),
        list(
            0..3,
            |n| *n,
            |n| {
                row((
                    column(button(("Raised ", n))).z_index(1),
                    button(("Plain ", n)),
                ))
            },
        )
        .height(200),
        button("After"),
    ))
}

// Would go wrong if only what is around a list, and not its rows, kept the written order.
#[test]
fn tab_goes_through_the_rows_of_a_list_with_raised_controls() {
    let mut app = testing::open(raised_in_rows);
    let names = [
        "Before", "", "Raised 0", "Plain 0", "Raised 1", "Plain 1", "Raised 2", "Plain 2", "After",
    ];
    let mut found = tabbed(&mut app, 9);
    // The list itself, which has no name.
    found[1].clear();
    assert_eq!(found, names);
}

#[widget]
fn dialog_over_raised() -> impl View {
    let open = use_state(false);
    column((
        column(button("Open").on_press(move || open.set(true))).z_index(1),
        button("Behind"),
        dialog(
            open,
            "Question",
            (column(button("Yes")).z_index(1), button("No")),
        ),
    ))
}

// Would go wrong if a raised control in the page came before the dialog in the order of Tab.
#[test]
fn a_dialog_over_raised_controls_takes_the_keyboard() {
    let mut app = testing::open(dialog_over_raised);
    app.click("Open");
    assert_eq!(app.focused_name().as_deref(), Some("Yes"));
    assert_eq!(tabbed(&mut app, 3), ["No", "Yes", "No"]);
}

fn layers_in_a_box() -> impl View {
    column((
        column((
            stack((
                text("Under").height(40),
                text("Layer").background(0xff0000).width(100),
            )),
            text("Follower").group_hover(|it| it.padding(20)),
        ))
        .align(Align::Start)
        .group()
        .hover(|it| it.padding_left(30)),
        stack((
            text("Lower").hover(|it| it.padding_left(30)),
            text("Upper").background(0xff0000).width(100),
        )),
    ))
    .align(Align::Start)
}

// Bug: a box lost its look under the pointer over a layer of its own. A sibling on top does take
// it away.
#[test]
fn a_box_keeps_its_looks_over_its_own_layers() {
    let mut app = testing::open(layers_in_a_box);
    away(&mut app);
    let rest = app.bounds("Follower");
    app.hover("Layer");
    let over = app.bounds("Follower");
    assert_eq!(over.origin.x - rest.origin.x, px(30.));
    assert!(over.size.width > rest.size.width);

    let rest = app.bounds("Lower").size;
    app.hover("Upper");
    assert_eq!(app.bounds("Lower").size, rest);
}

#[widget]
fn tabs_with_a_raised_panel() -> impl View {
    let open = use_state(0);
    let pressed = use_state("nothing");
    column((
        text(f!("Pressed: {pressed}")).height(20),
        column((
            pressable("Bar", text("Bar"))
                .on_press(move || pressed.set("bar"))
                .absolute()
                .top(0)
                .left(0)
                .z_index(1),
            tabs(
                "Parts",
                open,
                tab("One", || column(text("Panel")).z_index(5)),
            ),
        )),
    ))
}

// Bug (V5): the index of the root of a tab panel counted for the whole `tabs`.
#[test]
fn the_index_of_a_tab_panel_stays_in_the_tabs() {
    let mut app = testing::open(tabs_with_a_raised_panel);
    click_where(&mut app, "Bar");
    assert!(app.sees("Pressed: bar"));
}

#[widget]
fn raised_on_hover() -> impl View {
    let pressed = use_state("nothing");
    let raised = |it: Look| it.z_index(2);
    let over = |name| {
        pressable("Over", text(name))
            .on_press(move || pressed.set("over"))
            .absolute()
            .top(0)
            .left(100)
            .width(100)
            .height(40)
            .z_index(1)
    };
    let under = |name| {
        pressable(name, text(name))
            .on_press(move || pressed.set(name))
            .width(200)
            .height(40)
    };
    column((
        text(f!("Pressed: {pressed}")).height(20),
        column((under("Box").hover(raised), over("Over box"))),
        column((
            scroll(under("Scroll")).width(200).height(40).hover(raised),
            over("Over scroll"),
        )),
        column((
            button("Button")
                .width(200)
                .hover(raised)
                .on_press(move || pressed.set("Button")),
            over("Over button"),
        )),
    ))
}

// Bug (V10): `z_index` in a hover look did nothing.
#[test]
fn a_hover_look_raises_a_box() {
    let mut app = testing::open(raised_on_hover);
    for name in ["Box", "Scroll", "Button"] {
        let bounds = app.bounds(name);
        let (left, right): (f32, f32) = (bounds.left().into(), bounds.right().into());
        let middle = bounds.center().y.into();
        away(&mut app);
        app.click_at(right - 10., middle);
        assert!(app.sees("Pressed: over"), "{name} is under it at rest");
        // Over the part that shows, and from there to the part that was covered.
        app.context().simulate_mouse_move(
            point(px(left + 10.), px(middle)),
            None,
            Modifiers::none(),
        );
        app.context().run_until_parked();
        app.click_at(right - 10., middle);
        assert!(app.sees(&format!("Pressed: {name}")), "{name} is raised");
    }
}
