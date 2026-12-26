//! Text, headings, `f!` and the theme.

use rustyui::{prelude::*, testing};

// f!

struct User {
    name: String,
    tags: Vec<&'static str>,
}

#[test]
fn f_takes_any_expression() {
    let user = User {
        name: "Ann".to_string(),
        tags: vec!["a", "b"],
    };
    let (n, price, width) = (3, 4.5, 6);
    assert_eq!(f!("Hi {user.name}"), "Hi Ann");
    assert_eq!(f!("{n + 1} of {user.tags.len()}"), "4 of 2");
    assert_eq!(f!("Total: ${price:.2}"), "Total: $4.50");
    assert_eq!(f!("{n:>4}|{n:>width$}"), "   3|     3");
    assert_eq!(f!("{user.tags:?}"), r#"["a", "b"]"#);
    assert_eq!(f!("{i32::max(n, 9)} {u8::MAX:x}"), "9 ff");
    assert_eq!(f!("{{n}} plain é"), "{n} plain é");
    // The value is only looked at.
    assert_eq!(user.name, "Ann");
}

#[test]
fn f_finds_the_end_of_an_expression_with_quotes_and_braces() {
    let (n, tags) = (3, ["a", "b"]);
    assert_eq!(f!(r#"{n} item{if n == 1 { "" } else { "s" }}"#), "3 items");
    assert_eq!(f!(r#"{tags.join(", ")} {"}"} {'}'}"#), "a, b } }");
}

static CELSIUS: Atom<i32> = atom(|| 1);
static DOUBLED: Derived<i32> = derived(|| CELSIUS.get() * 2);

#[widget]
fn values_in_text() -> impl View {
    let count = use_state(0);
    let add = move || {
        count.update(|n| *n += 1);
        CELSIUS.set(5);
    };
    column((
        text(f!("Count: {count} next {count.get() + 1}")),
        text(f!("{CELSIUS} doubled {DOUBLED}")),
        button("Add").on_press(add),
    ))
}

#[test]
fn text_follows_the_values_in_it() {
    let mut app = testing::open(values_in_text);
    assert!(app.sees("Count: 0 next 1") && app.sees("1 doubled 2"));
    app.click("Add");
    assert!(app.sees("Count: 1 next 2") && app.sees("5 doubled 10"));
}

// Headings

#[widget]
fn headings() -> impl View {
    let n = use_state(0);
    let tags = ["a", "b"];
    column((
        heading1("One"),
        heading2("Two"),
        heading3(f!("Three {n}")),
        heading4(("Four ", n)),
        heading5("Five"),
        heading6("Six"),
        heading1("Big").size(60).color(0xff0000),
        text(("Tags: ", tags.join(", "), " page ", n.get() + 1)),
        button(("Add to ", n)).on_press(move || n.update(|n| *n += 1)),
    ))
}

#[test]
fn headings_get_smaller_by_level() {
    let mut app = testing::open(headings);
    let mut height = |name: &str| f32::from(app.bounds(name).size.height);
    let heights = ["Big", "One", "Two", "Three 0", "Four 0", "Five", "Six"].map(&mut height);
    assert!(heights.is_sorted_by(|a, b| a > b), "{heights:?}");
}

#[test]
fn headings_and_text_follow_groups() {
    let mut app = testing::open(headings);
    assert!(app.sees("Tags: a, b page 1"));
    app.click("Add to 0");
    for text in ["Three 1", "Four 1", "Tags: a, b page 2"] {
        assert!(app.sees(text), "{text}");
    }
}

#[test]
fn screen_readers_announce_text_and_heading_levels() {
    let mut app = testing::open(headings);
    let tree: Vec<_> = app.tree().iter().map(ToString::to_string).collect();
    assert_eq!(
        tree,
        [
            r#"Heading "One" level 1"#,
            r#"Heading "Two" level 2"#,
            r#"Heading "Three 0" level 3"#,
            r#"Heading "Four 0" level 4"#,
            r#"Heading "Five" level 5"#,
            r#"Heading "Six" level 6"#,
            r#"Heading "Big" level 1"#,
            r#"Label "Tags: a, b page 1""#,
            r#"Button "Add to 0""#,
        ]
    );
}

// Theme

#[widget]
fn themed() -> impl View {
    let theme = THEME.get();
    let is_dark = theme == Theme::dark();
    column((text(f!("dark {is_dark}")), button("Save").primary()))
}

#[test]
fn setting_the_theme_restyles_the_app() {
    let mut app = testing::open(themed);
    let base_look = |app: &mut testing::TestApp| {
        let context = app.context();
        context.update(|_, cx| gpui_base::Theme::global(cx).appearance)
    };
    assert!(app.sees("dark false"));
    assert_eq!(base_look(&mut app), gpui_base::ThemeAppearance::Light);

    app.change(|| THEME.set(Theme::dark()));
    assert!(app.sees("dark true"));
    assert_eq!(base_look(&mut app), gpui_base::ThemeAppearance::Dark);
}
