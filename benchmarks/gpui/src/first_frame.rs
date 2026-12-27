//! The counter, which says how long after the start of the process its first frame was done.
//! `T0` holds the start in nanoseconds since 1970, from `date +%s%N`.

use gpui::{Styled, canvas};
use rustyui::prelude::*;
use std::{
    cell::Cell,
    time::{SystemTime, UNIX_EPOCH},
};

thread_local! {
    static PAINTED: Cell<bool> = const { Cell::new(false) };
}

fn since_start() -> f64 {
    let start: u128 = std::env::var("T0")
        .expect("T0 is set")
        .parse()
        .expect("a number");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("after 1970");
    (now.as_nanos() - start) as f64 / 1e6
}

// The counter example, and an element of no size that hears of the frames.
#[widget]
fn counter(start: i32) -> impl View {
    let count = use_state(start);

    column((
        text(f!("Count: {count}")),
        button("Add").on_press(move || count.update(|n| *n += 1)),
        button("Reset").on_press(move || count.set(start)),
        raw(canvas(
            |_, _, _| {},
            |_, (), window, _| {
                if PAINTED.replace(true) {
                    return;
                }
                let drawn = since_start();
                // The first call comes before the first frame is presented, the second after.
                window.on_next_frame(move |window, _| {
                    window.refresh();
                    window.on_next_frame(move |_, cx| {
                        let presented = since_start();
                        println!(r#"{{"drawn_ms":{drawn:.1},"presented_ms":{presented:.1}}}"#);
                        cx.quit();
                    });
                });
            },
        )
        .absolute()),
    ))
    .gap(8)
}

pub fn run() {
    app("Counter").run(|| counter(0));
}
