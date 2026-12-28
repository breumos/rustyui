//! Looks as values, and the lengths and colours they are made of.

use gpui::{px, size};
use rustyui::{prelude::*, testing};

const PICTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fixtures/blue.png");

fn looks() -> impl View {
    let wide = || look().width(200).height(40);
    column((
        text("As it says").look(wide()),
        text("Before").width(300).look(wide()),
        text("After").look(wide()).width(300),
        text("In a look").look(look().width(10).look(wide())),
    ))
    .align(Align::Start)
}

#[test]
fn the_last_of_a_look_and_a_method_wins() {
    let mut app = testing::open(looks);
    let mut width = |name| app.bounds(name).size.width;
    assert_eq!(width("As it says"), px(200.));
    assert_eq!(width("Before"), px(200.));
    assert_eq!(width("After"), px(300.));
    assert_eq!(width("In a look"), px(200.));
}

fn halves() -> impl View {
    let half = percent(50);
    column((
        text("Text").width(half),
        button("Button").width(half),
        image(PICTURE, "Picture").width(half).padding(10),
        list(["Row"], |row| *row, text)
            .label("List")
            .width(half)
            .height(half),
        text("Whole").width(FULL),
        text("Own").width(300).width(AUTO),
    ))
    .align(Align::Start)
    .width(400)
    .height(600)
}

/// Bug: a widget that works out its size in pixels takes a part of the parent for nothing, or takes
/// it twice.
#[test]
fn a_percentage_is_that_of_the_parent_on_every_widget() {
    let mut app = testing::open(halves);
    assert_eq!(app.bounds("Text").size.width, px(200.));
    assert_eq!(app.bounds("Button").size.width, px(200.));
    assert_eq!(app.bounds("Picture").size.width, px(180.));
    assert_eq!(app.bounds("List").size, size(px(200.), px(300.)));
    assert_eq!(app.bounds("Whole").size.width, px(400.));
    assert!(app.bounds("Own").size.width < px(100.));
}

fn in_a_scroll() -> impl View {
    column(
        scroll(text("Inside").width(FULL))
            .padding(percent(10))
            .grow(),
    )
    .width(400)
    .height(300)
}

/// Bug: a scroll puts its own small padding in the place of a part of the parent.
#[test]
fn a_scroll_keeps_a_padding_in_percent() {
    let mut app = testing::open(in_a_scroll);
    let inside = app.bounds("Inside");
    assert_eq!((inside.origin.x, inside.size.width), (px(40.), px(320.)));
}

static BRAND: ColorToken = color_token(0x2563eb, 0x60a5fa);

#[widget]
fn themed() -> impl View {
    let is_dark = BRAND.get() == Color::new(0x60a5fa);
    column(
        text(if is_dark { "dark" } else { "light" })
            .height(rem(2))
            .background(BRAND),
    )
}

#[test]
fn a_token_and_a_rem_follow_the_theme_on_the_screen() {
    let mut app = testing::open(themed);
    assert_eq!(app.bounds("light").size.height, px(28.));
    app.change(|| {
        THEME.set(Theme {
            text_size: 20.,
            ..Theme::dark()
        });
    });
    assert_eq!(app.bounds("dark").size.height, px(40.));
}

static PRESSES: Atom<i32> = atom(|| 0);

fn a_part_around_a_text() -> impl View {
    let under = pressable("Under", text("")).width(800).height(300);
    stack((
        under.on_press(|| PRESSES.update(|presses| *presses += 1)),
        column(text("Hi").width(200).padding(percent(10)))
            .align(Align::Start)
            .width(800),
    ))
}

/// Bug: a text takes a padding in percent from its own width when it draws, and from that of the
/// parent when it is laid out, so the letters are not where their room is.
#[test]
fn the_letters_are_inside_a_padding_in_percent() {
    let mut app = testing::open(a_part_around_a_text);
    // Of an upper layer, only the letters keep the pointer from what is under it.
    app.click_at(25., 27.);
    assert_eq!(PRESSES.get(), 1);
    app.click_at(85., 87.);
    assert_eq!(PRESSES.get(), 1);
}
