//! `text_field` and `text_area`: typing, and staying the same as the bound value.

use rustyui::{prelude::*, testing, testing::TestApp};

static NAME: Atom<String> = atom(String::new);

// The shortcuts of the editor use Cmd on a Mac and Ctrl elsewhere. `press` cannot read `secondary-`.
const MAC: bool = cfg!(target_os = "macos");
const SELECT_ALL: &str = if MAC { "cmd-a" } else { "ctrl-a" };
const COPY: &str = if MAC { "cmd-c" } else { "ctrl-c" };
const CUT: &str = if MAC { "cmd-x" } else { "ctrl-x" };
const PASTE: &str = if MAC { "cmd-v" } else { "ctrl-v" };
const UNDO: &str = if MAC { "cmd-z" } else { "ctrl-z" };

fn value(app: &mut TestApp, field: &str) -> String {
    app.get(field).value.unwrap_or_default()
}

fn name_page() -> impl View {
    text_field("Name", &NAME)
}

// The caret and the selection of the editor

#[test]
fn text_is_edited_at_the_caret_and_the_selection() {
    let mut app = testing::open(name_page);
    app.click("Name");
    app.type_text("Ann");
    app.press("left left backspace");
    app.type_text("E");
    assert_eq!(value(&mut app, "Name"), "Enn");

    app.press(SELECT_ALL);
    app.press(CUT);
    assert_eq!(value(&mut app, "Name"), "");
    app.press(PASTE);
    app.press(PASTE);
    app.press("shift-left");
    app.type_text("a");
    app.change(|| assert_eq!(NAME.get(), "EnnEna"));

    app.press(UNDO);
    app.change(|| assert_eq!(NAME.get(), "EnnEnn"));
}

// Staying the same as the bound value

// Bug: the editor and the state answer each other, or drawing moves the caret to the end.
#[test]
fn typing_in_the_middle_keeps_the_caret_and_sets_each_value_once() {
    static SET: Atom<Vec<String>> = atom(Vec::new);

    #[widget]
    fn page() -> impl View {
        use_effect(NAME.get(), |name| SET.update(|set| set.push(name)));
        column((text_field("Name", &NAME), text(f!("Hello {NAME}"))))
    }
    let mut app = testing::open(page);
    app.click("Name");
    app.type_text("ad");
    app.press("left");
    app.type_text("bc");
    assert!(app.sees("Hello abcd"));
    app.change(|| assert_eq!(SET.get(), ["", "a", "ad", "abd", "abcd"]));
}

// Bug: a value that is set from outside never shows, or the next key brings back the old one.
#[test]
fn setting_the_value_from_outside_updates_the_field() {
    let mut app = testing::open(name_page);
    app.change(|| NAME.set("Bob".into()));
    assert_eq!(value(&mut app, "Name"), "Bob");

    app.click("Name");
    app.press("end");
    app.type_text("by");
    app.change(|| NAME.set("Al".into()));
    app.type_text("!");
    app.change(|| assert_eq!(NAME.get(), "Al!"));
}

// Bug: code that corrects what is typed moves the caret, so the next key lands in the wrong place.
#[test]
fn correcting_the_value_while_typing_keeps_the_caret() {
    #[widget]
    fn page() -> impl View {
        use_effect(NAME.get(), |name| {
            let digits: String = name.chars().filter(char::is_ascii_digit).collect();
            let grouped = match digits.len() {
                4..=6 => {
                    let (thousands, rest) = digits.split_at(digits.len() - 3);
                    format!("{thousands},{rest}")
                }
                _ => digits,
            };
            if grouped != name {
                NAME.set(grouped);
            }
        });
        column((text_field("One", &NAME), text_area("Many", &NAME)))
    }
    for field in ["One", "Many"] {
        let mut app = testing::open(page);
        app.click(field);
        app.type_text("1x9");
        app.press("left");
        app.type_text("2y3");
        assert_eq!(value(&mut app, field), "1,239");
        app.type_text("4");
        assert_eq!(value(&mut app, field), "12,349", "{field}");
    }
}

// Bug: after Enter the old text comes back, or Enter runs what was true at the first drawing.
#[test]
fn submit_clears_the_field_and_uses_the_latest_closure() {
    #[widget]
    fn page() -> impl View {
        let draft = use_state(String::new());
        let sent = use_state(Vec::<String>::new());
        let number = sent.with(Vec::len);
        let send = move || {
            sent.update(|sent| sent.push(format!("{number}:{}", draft.get())));
            draft.set(String::new());
        };
        column((
            text_field("Message", draft).on_submit(send),
            text(sent.get().join(" ")),
        ))
    }
    let mut app = testing::open(page);
    app.click("Message");
    app.type_text("hi");
    app.press("enter");
    assert_eq!(value(&mut app, "Message"), "");
    app.type_text("yo");
    app.press("enter");
    app.type_text("z");
    assert!(app.sees("0:hi 1:yo"));
    assert_eq!(value(&mut app, "Message"), "z");
}

// Bug: Enter panics when `on_submit` removes what the field is bound to.
#[test]
fn submit_may_remove_what_the_field_is_bound_to() {
    static DRAFT: Atom<Option<String>> = atom(|| Some(String::new()));

    #[widget]
    fn page() -> impl View {
        column(when(DRAFT.with(Option::is_some), || {
            text_field("Title", DRAFT.bind(|draft| draft.as_mut().unwrap()))
                .on_submit(|| DRAFT.set(None))
        }))
    }
    let mut app = testing::open(page);
    app.click("Title");
    app.type_text("a");
    app.press("enter");
    assert!(app.find("Title").is_none());
}

// Bug: the field keeps the text of the first record, or writes it into the second.
#[test]
fn a_field_that_gets_another_bind_shows_and_changes_that_one() {
    #[widget]
    fn page() -> impl View {
        let second = use_state(false);
        let (a, b) = (use_state("Ann".to_string()), use_state("Bob".to_string()));
        column((
            text_field("Name", if second.get() { b } else { a }),
            button("Switch").on_press(move || second.toggle()),
            text(f!("{a} {b}")),
        ))
    }
    let mut app = testing::open(page);
    app.click("Name");
    app.press("end");
    app.type_text("a");
    app.click("Switch");
    assert_eq!(value(&mut app, "Name"), "Bob");

    app.press("shift-tab end");
    app.press(UNDO);
    app.type_text("by");
    assert!(app.sees("Anna Bobby"));
}

// What people and screen readers find

#[test]
fn a_password_is_hidden_from_screen_readers_and_the_clipboard() {
    #[widget]
    fn page() -> impl View {
        let locked = use_state(false);
        column((
            text_field("Password", &NAME)
                .password()
                .disabled(locked.get()),
            button("Lock").on_press(move || locked.set(true)),
        ))
    }
    let mut app = testing::open(page);
    app.click("Password");
    app.type_text("secret");
    app.press(SELECT_ALL);
    app.press(COPY);
    app.change(|| assert_eq!(NAME.get(), "secret"));
    assert_eq!(
        app.get("Password").to_string(),
        r#"PasswordInput "Password" focused"#
    );
    assert!(app.context().read_from_clipboard().is_none());

    app.click("Lock");
    assert_eq!(
        app.get("Password").to_string(),
        r#"PasswordInput "Password" disabled"#
    );
    assert!(
        !app.tree()
            .iter()
            .any(|entry| format!("{entry:?}").contains("secret"))
    );
}

#[test]
fn a_disabled_field_ignores_typing_and_tab() {
    #[widget]
    fn page() -> impl View {
        let a = use_state("a".to_string());
        column((
            text_field("One", a).disabled(true),
            text_area("Many", a).disabled(true),
            text_field("Next", use_state(String::new())),
        ))
    }
    let mut app = testing::open(page);
    for field in ["One", "Many"] {
        app.click(field);
        app.type_text("x");
        assert_eq!(value(&mut app, field), "a");
        assert!(app.get(field).disabled);
    }
    app.press("tab");
    assert_eq!(app.focused().unwrap().name, "Next");
    app.press("tab");
    assert_eq!(app.focused().unwrap().name, "Next");
}

#[test]
fn enter_adds_a_line_and_tab_leaves_a_text_area() {
    #[widget]
    fn page() -> impl View {
        column((
            text_field("Before", use_state(String::new())),
            text_area("Notes", &NAME),
            text_field("After", use_state(String::new())),
        ))
    }
    let mut app = testing::open(page);
    app.click("Notes");
    app.type_text("a");
    app.press("enter");
    app.type_text("b");
    app.press("tab");
    assert_eq!(app.focused().unwrap().name, "After");
    app.press("shift-tab shift-tab");
    assert_eq!(app.focused().unwrap().name, "Before");
    app.change(|| assert_eq!(NAME.get(), "a\nb"));
}

#[test]
fn rows_set_the_height_and_long_text_does_not_change_it() {
    #[widget]
    fn page() -> impl View {
        column((
            text_area("Two", &NAME).rows(2),
            text_area("Four", &NAME).rows(4),
        ))
    }
    let mut app = testing::open(page);
    let mut height = |field| f32::from(app.bounds(field).size.height);
    let (two, four) = (height("Two"), height("Four"));
    assert!((four / two - 2.).abs() < 0.05, "{two} and {four}");

    app.change(|| NAME.set("line\n".repeat(20)));
    assert_eq!(f32::from(app.bounds("Two").size.height), two);
}

#[test]
fn the_label_focuses_the_field_and_can_be_hidden() {
    #[widget]
    fn page() -> impl View {
        column((
            text_field("Shown", use_state(String::new())),
            text_field("Hidden", use_state(String::new()))
                .hide_label()
                .placeholder("Search"),
        ))
    }
    let mut app = testing::open(page);
    let field = app.bounds("Shown");
    app.click_at(field.left().into(), f32::from(field.top()) - 15.);
    app.type_text("a");
    assert_eq!(value(&mut app, "Shown"), "a");

    assert!(app.sees("Shown"));
    assert!(!app.sees("Hidden"));
    assert_eq!(app.get("Hidden").placeholder.as_deref(), Some("Search"));
}

// Bug: a disabled text area cuts off the lines below `rows`, and nothing can scroll to them.
#[test]
fn a_disabled_text_area_shows_all_its_lines() {
    #[widget]
    fn page() -> impl View {
        let five = use_state("a\nb\nc\nd\ne".to_string());
        column(text_area("Notes", five).rows(2).disabled(true))
    }
    let mut app = testing::open(page);
    let (field, value) = (app.bounds("Notes"), app.bounds("a\nb\nc\nd\ne"));
    assert!(value.bottom() <= field.bottom(), "{value:?} in {field:?}");
}
