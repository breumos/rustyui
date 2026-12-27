//! Bugs from the fourth review.

use gpui::{Keystroke, VisualContext};
use rustyui::{prelude::*, testing};

static FRUIT: Atom<u8> = atom(|| 0);

#[widget]
fn picker() -> impl View {
    select(
        "Fruit",
        &FRUIT,
        [(1, "Apple"), (2, "Banana"), (3, "Cherry")],
    )
}

#[widget]
fn links() -> impl View {
    column((
        link("Mail", "MAILTO:ann@example.com"),
        link("Padded", "  HTTPS://example.com/a  "),
        link("File", "file:///etc/passwd"),
        link("Script", "javascript:alert(1)"),
        link("Custom", "calc://open"),
        link("Own", "file:///etc/hosts").on_press(|| {}),
    ))
}

#[widget]
fn mail_links() -> impl View {
    column((
        link("Plain", "mailto:ann@example.com?subject=Hi&body=Bye"),
        link(
            "Attach",
            "mailto:ann@example.com?subject=Hi&attach=/home/me/key",
        ),
        link("Upper", "mailto:ann@example.com?ATTACHMENT=/home/me/key"),
        link("Encoded", "mailto:ann@example.com?%61ttach=/home/me/key"),
    ))
}

/// Sends keys one after the other without letting the screen draw in between, as a busy app
/// gets them.
fn send_together(app: &mut testing::TestApp, keys: &[&'static str]) {
    let window = app.context().window_handle();
    for key in keys {
        let keystroke = Keystroke::parse(key).unwrap();
        app.context().dispatch_keystroke(window, keystroke);
    }
    app.context().run_until_parked();
}

// Bug X-01: Enter chose the option that was active when the list was last drawn.
#[test]
fn keys_that_arrive_together_act_on_the_option_they_find() {
    let mut app = testing::open(picker);
    app.press("tab enter");
    send_together(&mut app, &["down", "enter"]);
    assert_eq!(
        app.get("Fruit").to_string(),
        r#"ComboBox "Fruit" value "Banana" collapsed focused"#
    );

    let mut app = testing::open(picker);
    app.press("tab enter");
    send_together(&mut app, &["down", "down", "enter"]);
    assert_eq!(
        app.get("Fruit").to_string(),
        r#"ComboBox "Fruit" value "Cherry" collapsed focused"#
    );
}

// Bug X-01: a typed letter followed by Enter chose the old option.
#[test]
fn a_typed_letter_and_enter_that_arrive_together_choose_the_match() {
    let mut app = testing::open(picker);
    app.press("tab enter");
    let window = app.context().window_handle();
    let letter = Keystroke {
        key: "c".into(),
        key_char: Some("c".into()),
        ..Keystroke::parse("c").unwrap()
    };
    app.context().dispatch_keystroke(window, letter);
    send_together(&mut app, &["enter"]);
    assert_eq!(
        app.get("Fruit").to_string(),
        r#"ComboBox "Fruit" value "Cherry" collapsed focused"#
    );
}

// Bug X-02: `link` handed any address to the operating system.
#[test]
fn link_opens_only_web_and_mail_addresses() {
    for (name, opened) in [
        ("Mail", Some("MAILTO:ann@example.com")),
        ("Padded", Some("HTTPS://example.com/a")),
        ("File", None),
        ("Script", None),
        ("Custom", None),
        ("Own", None),
    ] {
        // A fresh app each time, because the app remembers the last address it opened.
        let mut app = testing::open(links);
        app.click(name);
        assert_eq!(app.opened_url().as_deref(), opened, "{name}");
    }
}

// Review 5: a mail client may attach the file that a `mailto` address names.
#[test]
fn a_mail_link_that_attaches_a_file_is_refused() {
    for (name, opened) in [
        ("Plain", Some("mailto:ann@example.com?subject=Hi&body=Bye")),
        ("Attach", None),
        ("Upper", None),
        ("Encoded", None),
    ] {
        let mut app = testing::open(mail_links);
        app.click(name);
        assert_eq!(app.opened_url().as_deref(), opened, "{name}");
    }
}

// Bug X-04: `HTTP://` was taken for a file path, so the message about the web was skipped.
#[test]
#[should_panic(expected = "images from the web are not in the alpha")]
fn an_upper_case_web_address_gets_the_web_message() {
    let _ = image("HTTP://example.com/cat.png", "A cat");
}
