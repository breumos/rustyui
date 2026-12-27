//! The screen written as an app developer would write it with RustyUI.

use crate::common::{self, Probe, header_rendered, item_rendered, setup};
use rustyui::prelude::*;
use std::cell::Cell;

/// The value that every item adds to its own count.
static SHARED: Atom<i64> = atom(|| 0);

thread_local! {
    // For the driver, which changes state from outside as an event handler would.
    static HEADER: Cell<Option<State<u32>>> = const { Cell::new(None) };
    static IDS: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    static TARGET: Cell<Option<State<i64>>> = const { Cell::new(None) };
}

#[widget]
fn item(id: usize) -> impl View {
    let count = use_state(0_i64);
    let value = count.get() + SHARED.get();
    item_rendered(id, value);
    if id == setup().n / 2 {
        TARGET.set(Some(count));
    }

    row((
        text(f!("Item {id}")),
        text(f!("{value}")),
        button("Add").on_press(move || count.update(|n| *n += 1)),
    ))
    .gap(8)
    .padding(4)
}

#[widget]
fn screen() -> impl View {
    let header = use_state(0_u32);
    let ids = use_state_with(|| {
        let setup = setup();
        // The driver mounts the items of a scroll area itself.
        let full = setup.virtual_list || !setup.drive;
        (0..if full { setup.n } else { 0 }).collect::<Vec<usize>>()
    });
    HEADER.set(Some(header));
    IDS.set(Some(ids));
    header_rendered(header.get(), ids.with(Vec::len));

    let items = if setup().virtual_list {
        list(ids.get(), |id| *id, item).grow().view()
    } else {
        scroll((
            raw(Probe::Head),
            each(ids.get(), |id| *id, item),
            raw(Probe::Tail),
        ))
        .grow()
        .view()
    };

    column((
        raw(Probe::First),
        text(f!("Header {header}")),
        items,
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

pub fn ids() -> Vec<usize> {
    IDS.get().expect("the screen is open").get()
}

pub fn bump_one() {
    TARGET
        .get()
        .expect("item n / 2 is on screen")
        .update(|n| *n += 1);
}

pub fn bump_header() {
    HEADER
        .get()
        .expect("the screen is open")
        .update(|n| *n += 1);
}

pub fn bump_all() {
    SHARED.update(|n| *n += 1);
}
