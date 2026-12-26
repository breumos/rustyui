//! The counter from `docs/api.md`. Run it with `cargo run --example counter`.

use rustyui::prelude::*;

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

fn main() {
    app("Counter").run(|| counter(0));
}
