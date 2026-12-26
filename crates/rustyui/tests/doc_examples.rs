//! The other examples from `docs/api.md`, together on one page.

use rustyui::{prelude::*, testing};

#[widget]
fn counter(start: i32) -> impl View {
    let count = use_state(start);

    column((
        text(f!("Count: {count}")),
        button("Add").on_press(move || count.update(|n| *n += 1)),
        button("Reset").on_press(move || count.set(start)),
    ))
    .gap(8)
}

#[widget]
fn card(
    title: String,
    children: Children,
    #[prop] subtitle: Option<String>,
    #[prop(default = 16)] inset: i32,
    #[prop] on_close: Callback,
) -> impl View {
    column((
        row((
            text(title).bold(),
            icon_button("x", "Close").on_press(on_close),
        )),
        subtitle.map(|s| text(s).color(0x888888)),
        children,
    ))
    .padding(inset)
}

#[hook]
fn use_toggle(first: bool) -> (State<bool>, impl Fn() + Copy + 'static) {
    let on = use_state(first);
    (on, move || on.toggle())
}

static NAME: Atom<String> = atom(|| "zed".to_string());

#[widget]
fn hook_in_an_if() -> impl View {
    let on = use_state(false);
    let extra = if on.get() { use_state(7).get() } else { 0 };
    let after = use_state(1);
    let flip = move || {
        on.toggle();
        after.update(|n| *n += 1);
    };
    column((
        text_field("Name", &NAME),
        text(f!("hi {NAME}")),
        text(f!("{extra} {after}")),
        button("flip").on_press(flip),
    ))
}

#[widget]
fn page() -> impl View {
    let open = use_state(true);
    let (dark, toggle_dark) = use_toggle(false);
    let billing = move || {
        card(
            "Billing",
            (text("Visa"), button("Change").on_press(toggle_dark)),
        )
        .subtitle("Monthly")
        .on_close(move || open.set(false))
    };
    column((
        counter(3),
        when(open.get(), billing),
        text(f!("dark {dark}")),
        hook_in_an_if(),
    ))
}

#[test]
fn every_example_works() {
    let mut app = testing::open(page);
    app.click("Add");
    assert!(app.sees("Count: 4"));
    app.click("Reset");
    assert!(app.sees("Count: 3"));

    assert!(app.sees("Monthly"));
    app.click("Change");
    assert!(app.sees("dark true"));
    app.click("Close");
    assert!(!app.sees("Billing"));

    assert!(app.sees("0 1"));
    app.click("flip");
    assert!(app.sees("7 2"));
    app.click("flip");
    assert!(app.sees("0 3"));

    app.click("Name");
    app.type_text("!");
    assert!(app.sees("hi zed!"));
}
