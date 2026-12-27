//! The RustyUI counter, to see that an app starts and answers a click.

use rustyui::prelude::*;
use rustyui_web_bench::page;

#[widget]
fn counter() -> impl View {
    let count = use_state(0);
    use_effect((), |()| page::log("FIRSTFRAME"));
    column((
        text(f!("Count: {count}")),
        button("Add").on_press(move || count.update(|n| *n += 1)),
    ))
    .gap(8)
    .padding(16)
}

fn main() {
    gpui_platform::web_init();
    app("Counter").run(counter);
}
