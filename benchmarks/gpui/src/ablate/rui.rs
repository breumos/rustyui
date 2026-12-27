//! The RustyUI steps: text only, a row of texts, the whole item.

use crate::{
    Variant,
    common::{self, Probe, header_rendered, item_rendered},
    variant,
};
use rustyui::prelude::*;
use std::cell::Cell;

thread_local! {
    static IDS: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    static TARGET: Cell<Option<State<i64>>> = const { Cell::new(None) };
}

static SHARED: Atom<i64> = atom(|| 0);

fn count_of(id: usize) -> (State<i64>, i64) {
    let count = use_state(0_i64);
    let value = count.get() + SHARED.get();
    item_rendered(id, value);
    if id == crate::N / 2 {
        TARGET.set(Some(count));
    }
    (count, value)
}

#[widget]
fn item_text(id: usize) -> impl View {
    let (_, value) = count_of(id);
    text(f!("Item {id}: {value}")).height(40)
}

#[widget]
fn item_row(id: usize) -> impl View {
    let (_, value) = count_of(id);
    row((text(f!("Item {id}")), text(f!("{value}"))))
        .gap(8)
        .padding(4)
        .height(40)
}

#[widget]
fn item_full(id: usize) -> impl View {
    let (count, value) = count_of(id);
    row((
        text(f!("Item {id}")),
        text(f!("{value}")),
        button("Add").on_press(move || count.update(|n| *n += 1)),
    ))
    .gap(8)
    .padding(4)
}

/// A card as an app developer writes it in RustyUI.
#[widget]
fn item_card(id: usize) -> impl View {
    let (count, value) = count_of(id);
    let theme = THEME.get();
    column((
        text(f!("Card {id}")).bold(),
        text(f!("Opened {value} times")).color(theme.muted_text),
        row((
            text(f!("Count: {value}")),
            button("Add").on_press(move || count.update(|n| *n += 1)),
            button("Reset").on_press(move || count.set(0)),
        ))
        .gap(8)
        .center(),
    ))
    .gap(4)
    .padding(12)
    .radius(6)
    .border(1, theme.border)
    .background(theme.surface)
}

#[widget]
fn screen() -> impl View {
    let ids = use_state_with(Vec::<usize>::new);
    IDS.set(Some(ids));
    header_rendered(0, ids.with(Vec::len));
    let items = match variant() {
        Variant::RuiText => each(ids.get(), |id| *id, item_text),
        Variant::RuiRow => each(ids.get(), |id| *id, item_row),
        Variant::RuiCards => each(ids.get(), |id| *id, item_card),
        _ => each(ids.get(), |id| *id, item_full),
    };
    column((
        raw(Probe::First),
        text("Header 0"),
        scroll((
            raw(Probe::Head),
            std::env::var_os("DEPTH").map(|_| raw(crate::Depth)),
            items,
            raw(Probe::Tail),
        ))
        .grow(),
        raw(Probe::Last),
    ))
    .grow()
}

pub fn run() {
    app("Bench")
        .size(common::WIDTH as u32, common::HEIGHT as u32)
        .run(screen);
}

pub fn set_ids(ids: Vec<usize>) {
    IDS.get().expect("the screen is open").set(ids);
}

pub fn bump_one() {
    TARGET
        .get()
        .expect("item n / 2 is on screen")
        .update(|n| *n += 1);
}
