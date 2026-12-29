//! What both implementations share: which app runs, the actions, and what the app code reports.

use std::{cell::{Cell, RefCell}, collections::HashMap};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Case {
    Todo,
    Board,
    Trading,
    Chat,
    Dashboard,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    /// Shows or hides the whole app inside an open window.
    Show(bool),
    // Todo
    Toggle,
    FilterTodos,
    AddOrRemove,
    // Board
    Edit,
    Move,
    FilterCards,
    /// Drags the divider beside the projects.
    Drag,
    // Trading
    Tick,
    Sort,
    /// Puts the table back in its first order.
    Unsort,
    // Chat
    /// Adds two words to the newest message.
    Stream,
    // Dashboard
    Metric,
    Progress,
    Theme,
}

pub const TODO: u32 = 5;
pub const CARD: u32 = 6;
pub const MESSAGE: u32 = 0;
pub const METRIC: u32 = 7;

#[derive(Clone, Copy)]
pub struct Setup {
    pub case: Case,
    #[allow(dead_code, reason = "RustyUI has no cached views")]
    pub cached: bool,
    /// `run`, `idle` or `first-frame`.
    pub mode: Mode,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Run,
    Idle,
    FirstFrame,
}

/// What the app code rendered. It proves that a sample changed what is on screen.
#[derive(Default)]
pub struct Seen {
    pub draw: u64,
    /// The last value under a name, and the drawing that rendered it.
    pub values: HashMap<&'static str, (u64, i64)>,
    /// The todos, cards, table rows, messages or metrics of this drawing.
    pub items: Vec<u32>,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::default();
    static SETUP: Cell<Option<Setup>> = const { Cell::new(None) };
}

pub fn set_setup(setup: Setup) {
    SETUP.set(Some(setup));
}

pub fn setup() -> Setup {
    SETUP.get().expect("set in main")
}

pub fn seen<R>(f: impl FnOnce(&mut Seen) -> R) -> R {
    SEEN.with_borrow_mut(f)
}

pub fn note(name: &'static str, value: i64) {
    seen(|seen| {
        let draw = seen.draw;
        seen.values.insert(name, (draw, value));
    });
}

pub fn note_item(id: u32) {
    seen(|seen| seen.items.push(id));
}
