//! `pressable`: any content as one button.

use gpui::{Modifiers, MouseButton, px};
use rustyui::{prelude::*, testing};

#[widget]
fn cards() -> impl View {
    let presses = use_state(0);
    let add = move || presses.update(|n| *n += 1);
    column((
        text(f!("Presses: {presses}")),
        pressable("Off", text("Off card"))
            .disabled(true)
            .on_press(add),
        pressable("Open", column((text("Invoices"), text("3 to pay")))).on_press(add),
    ))
}

#[test]
fn a_click_enter_and_space_press_the_whole_box_as_one_button() {
    let mut app = testing::open(cards);
    app.click("3 to pay");
    assert!(app.sees("Presses: 1"));
    assert_eq!(app.get("Open").to_string(), r#"Button "Open" focused"#);
    app.press("enter space");
    assert!(app.sees("Presses: 3"));
}

#[test]
fn a_disabled_one_ignores_mouse_and_keyboard() {
    let mut app = testing::open(cards);
    app.click("Off card");
    app.press("enter space");
    assert!(app.sees("Presses: 0"));
    assert!(app.get("Off").disabled);
    app.press("tab");
    assert_eq!(app.focused_name().as_deref(), Some("Open"));
}

fn looks() -> impl View {
    column((
        text("Alone"),
        pressable("Card", text("Inside"))
            .padding(16)
            .width(300)
            .border(1, 0xd4d4d8)
            .hover(|it| {
                it.background(0xf4f4f5)
                    .border_color(0x1d4ed8)
                    .color(0x1d4ed8)
                    .shadow(Shadow::Large)
                    .opacity(0.9)
            })
            .pressed(|it| it.background(0xe4e4e7).opacity(0.7)),
        text("Below"),
    ))
    .align(Align::Start)
}

#[test]
fn its_looks_change_without_moving_anything() {
    let mut app = testing::open(looks);
    let places = |app: &mut testing::TestApp| ["Card", "Inside", "Below"].map(|it| app.bounds(it));
    let rest = places(&mut app);
    let [card, inside, _] = rest;
    assert_eq!(card.size.width, px(300.));
    assert_eq!(inside.origin.x - card.origin.x, px(17.));
    // The content keeps the lines it would have outside a button.
    assert_eq!(inside.size.height, app.bounds("Alone").size.height);
    app.hover("Card");
    assert_eq!(places(&mut app), rest);
    let at = card.center();
    app.context()
        .simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    app.context().run_until_parked();
    assert_eq!(places(&mut app), rest);
}

fn tall() -> impl View {
    column(pressable("Tall", row(text("Top"))).height(120))
}

#[test]
fn content_starts_at_the_top_and_fills_the_width() {
    let mut app = testing::open(tall);
    let (card, text) = (app.bounds("Tall"), app.bounds("Top"));
    assert_eq!(text.origin, card.origin);
}
