//! Uses a page with every widget at random, and checks after each action what must always be true.
//!
//! A failure prints its seed and the last actions. `SEED=7 RUNS=1` repeats the run with seed 7. High
//! `RUNS` and `ACTIONS` search for longer.

use gpui::{InputEvent, KeyUpEvent, Keystroke, ScrollDelta, ScrollEvent, VisualContext, point, px};
use gpui_base::test_support;
use rustyui::{
    prelude::*,
    testing::{self, Entry, TestApp},
};
use std::time::Duration;

static ROWS: Atom<Vec<u32>> = atom(|| (0..8).collect());
static DISABLED: Atom<bool> = atom(|| false);
static PART: Atom<bool> = atom(|| true);
static OPEN: Atom<bool> = atom(|| false);
static OPEN_ABOVE: Atom<bool> = atom(|| false);
static TAB: Atom<usize> = atom(|| 0);
static COUNT: Atom<u32> = atom(|| 0);
static NAME: Atom<String> = atom(String::new);
static NOTES: Atom<String> = atom(String::new);
static AGREE: Atom<bool> = atom(|| false);
static SIZE: Atom<u32> = atom(|| 1);

const SIZES: [(u32, &str); 3] = [(1, "Small"), (2, "Medium"), (3, "Large")];

#[widget]
fn page() -> impl View {
    let off = DISABLED.get();
    column((
        row((
            button("Count")
                .disabled(off)
                .on_press(|| COUNT.update(|n| *n += 1)),
            tooltip("Later", button("Start").on_press(start_task)),
            icon_button("x", "Remove part").on_press(|| PART.set(false)),
            link("Docs", "https://example.com"),
            button("Open").primary().on_press(|| OPEN.set(true)),
            spinner(),
        )),
        PART.get().then(part),
        row((
            text_field("Name", &NAME).disabled(off),
            text_field("Secret", use_state(String::new())).password(),
            select("Size", &SIZE, SIZES).disabled(off),
        )),
        row((
            text_area("Notes", &NOTES),
            checkbox("Agree", &AGREE).disabled(off),
            switch("Loud", use_state(false)),
            radio_group("Size again", &SIZE, SIZES),
        )),
        row((
            list(ROWS.get(), |n| *n, person)
                .label("People")
                .height(160)
                .grow(),
            scrolls(),
            tabs(
                "Views",
                &TAB,
                (
                    tab("Form", || text_field("Tab field", use_state(String::new()))),
                    tab("Rows", || {
                        list(0..30_u32, |n| *n, field_row)
                            .label("Fields")
                            .height(100)
                    }),
                    tab("Long", || {
                        scroll(each(0..20, |n| *n, |n| button(("Long ", n))))
                            .label("Long")
                            .height(100)
                    }),
                ),
            ),
        ))
        .height(180),
        settings(),
        button("End"),
    ))
}

fn start_task() {
    spawn(async {
        sleep(Duration::from_millis(700)).await;
        toast("Done");
        PART.update(|part| *part = !*part);
    });
}

#[widget]
fn part() -> impl View {
    let street = use_state(String::new());
    row((
        text_field("Street", street).hide_label(),
        button("Close part").on_press(|| PART.set(false)),
        text_field("Zip", use_state(String::new())).hide_label(),
    ))
}

#[widget]
fn field_row(n: u32) -> impl View {
    text_field(("Field ", n), use_state(String::new())).hide_label()
}

#[widget]
fn person(n: u32) -> impl View {
    let (open, nick, size) = (use_state(false), use_state(String::new()), use_state(1));
    let remove = move || ROWS.update(|rows| rows.retain(|row| *row != n));
    row((
        text_field(("Person ", n), use_state(String::new())).hide_label(),
        checkbox(("Done ", n), use_state(false)),
        button(("Edit ", n)).on_press(move || open.set(true)),
        dialog(
            open,
            "In person",
            (
                text_field("In nick", nick),
                select("In size", size, SIZES),
                button("In remove").danger().on_press(remove),
            ),
        ),
    ))
}

#[widget]
fn scrolls() -> impl View {
    scroll((
        button("Outer"),
        scroll(each(0..5, |n| *n, |n| button(("Inner ", n))))
            .label("Inside")
            .height(70),
        scroll(row(each(0..5, |n| *n, |n| button(("Side ", n)))))
            .label("Sideways")
            .horizontal(),
        text_field("Below", use_state(String::new())),
    ))
    .label("Outside")
    .grow()
}

#[widget]
fn settings() -> impl View {
    dialog(
        &OPEN,
        "In settings",
        (
            text_area("In notes", use_state(String::new())),
            list(0..20_u32, |n| *n, in_row).label("In rows").height(120),
            button("In more").on_press(|| OPEN_ABOVE.set(true)),
            dialog(
                &OPEN_ABOVE,
                "In above",
                (
                    text_field("In deep", use_state(String::new())),
                    button("In close").on_press(|| OPEN.set(false)),
                ),
            ),
        ),
    )
}

#[widget]
fn in_row(n: u32) -> impl View {
    text_field(("In field ", n), use_state(String::new())).hide_label()
}

/// SplitMix64: the same seed gives the same actions.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % end as u64) as usize
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// A change that comes from outside, such as from a sync.
#[derive(Clone, Copy, Debug)]
enum Change {
    AddRow,
    RemoveRow(usize),
    TurnRows,
    ClearRows,
    Part,
    Disable,
    Dialog,
    DialogAbove,
    Tab(usize),
    Theme,
}

impl Change {
    fn random(random: &mut Random) -> Self {
        match random.below(20) {
            0..5 => Self::AddRow,
            5..10 => Self::RemoveRow(random.below(8)),
            10 => Self::TurnRows,
            11 => Self::ClearRows,
            12..15 => Self::Part,
            15 => Self::Disable,
            16 => Self::Dialog,
            17 => Self::DialogAbove,
            18 => Self::Tab(random.below(3)),
            _ => Self::Theme,
        }
    }

    fn apply(self) {
        match self {
            Self::AddRow => ROWS.update(|rows| {
                let new = rows.iter().max().map_or(0, |last| last + 1);
                rows.insert(rows.len() / 2, new);
            }),
            Self::RemoveRow(index) => ROWS.update(|rows| {
                if index < rows.len() {
                    rows.remove(index);
                }
            }),
            Self::TurnRows => ROWS.update(|rows| rows.reverse()),
            Self::ClearRows => ROWS.set(Vec::new()),
            Self::Part => PART.update(|part| *part = !*part),
            Self::Disable => DISABLED.update(|off| *off = !*off),
            Self::Dialog => OPEN.update(|open| *open = !*open),
            Self::DialogAbove => OPEN_ABOVE.update(|open| *open = !*open),
            Self::Tab(index) => TAB.set(index),
            Self::Theme => THEME.set(if THEME.get() == Theme::dark() {
                Theme::light()
            } else {
                Theme::dark()
            }),
        }
    }
}

/// The page, and what a failure has to say.
struct User {
    app: TestApp,
    random: Random,
    seed: u64,
    log: Vec<String>,
    /// What had the keyboard when no dialog was open.
    on_page: Option<String>,
}

impl Drop for User {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let last = self.log.len().saturating_sub(25);
            eprintln!(
                "seed {}, after {} actions, the last ones:\n  {}",
                self.seed,
                self.log.len(),
                self.log[last..].join("\n  ")
            );
        }
    }
}

fn is_field(entry: &Entry) -> bool {
    ["TextInput", "MultilineTextInput"].contains(&entry.role.as_str())
}

fn in_dialog(entry: &Entry) -> bool {
    entry.name.starts_with("In ") || SIZES.iter().any(|(_, size)| *size == entry.name)
}

impl User {
    fn new(seed: u64) -> Self {
        Self {
            app: testing::open(page),
            random: Random(seed),
            seed,
            log: Vec::new(),
            on_page: None,
        }
    }

    fn note(&mut self, action: String) {
        self.log.push(action);
    }

    fn dialog_is_open(&mut self) -> bool {
        self.app.tree().iter().any(|entry| entry.role == "Dialog")
    }

    fn count_has_keyboard(&mut self) -> bool {
        let focused = self.app.focused();
        focused.is_some_and(|focused| focused.name == "Count" && !focused.disabled)
    }

    fn act(&mut self) {
        match self.random.below(100) {
            0..30 => self.press_tab(),
            30..50 => self.press_key(),
            50..65 => self.type_letters(),
            65..78 => self.click(),
            78..84 => self.turn_wheel(),
            84..88 => self.wait(),
            88..91 => self.hold_key_during_change(),
            _ => self.change(),
        }
        self.check();
    }

    fn press_tab(&mut self) {
        let key = self.random.pick(&["tab", "tab", "shift-tab"]);
        self.note(key.to_string());
        self.app.press(key);
        assert!(self.app.focused().is_some(), "{key} lost the keyboard");
    }

    fn press_key(&mut self) {
        let key = self.random.pick(&[
            "enter",
            "enter",
            "space",
            "space",
            "escape",
            "up",
            "down",
            "down",
            "left",
            "right",
            "home",
            "end",
            "pageup",
            "pagedown",
            "backspace",
        ]);
        self.note(key.to_string());
        let presses = matches!(key, "enter" | "space") && self.count_has_keyboard();
        let before = COUNT.get();
        self.app.press(key);
        assert_eq!(COUNT.get(), before + u32::from(presses), "presses");
    }

    fn type_letters(&mut self) {
        for _ in 0..=self.random.below(3) {
            let letter = self.random.pick(&["a", "e", "l", "m", "s", "x"]);
            let before = self.app.focused();
            self.note(format!("type {letter}"));
            self.app.type_text(letter);
            if let Some(field) = before.filter(is_field) {
                let after = self.app.focused().expect("typing keeps the keyboard");
                assert_eq!(after.name, field.name);
                let length = |entry: Entry| entry.value.unwrap_or_default().len();
                assert_eq!(length(after), length(field) + 1, "a letter is lost");
            }
        }
    }

    fn click(&mut self) {
        let mut shown = self
            .app
            .context()
            .update(|window, _| test_support::snapshots(window));
        shown.retain(|element| element.visible() && element.label().is_some());
        let element = &shown[self.random.below(shown.len())];
        let (bounds, label) = (element.bounds(), element.label().map(str::to_string));
        // Also close to the edges, where a control can be cut off.
        let mut part = || (self.random.below(9) + 1) as f32 / 10.;
        let at = bounds.origin + point(bounds.size.width * part(), bounds.size.height * part());
        self.note(format!("click {} at {at:?}", label.unwrap_or_default()));
        self.app.click_at(at.x.into(), at.y.into());
    }

    fn turn_wheel(&mut self) {
        let at = point(
            px(self.random.below(900) as f32),
            px(self.random.below(640) as f32),
        );
        let down = self.random.pick(&[-400., -60., -10., 10., 60., 400.]);
        self.note(format!("wheel {down} at {at:?}"));
        let before = self.app.focused_name();
        self.app.context().simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.), px(-down))),
            ..ScrollEvent::default()
        });
        self.app.change(|| ());
        assert_eq!(self.app.focused_name(), before, "the wheel moved the focus");
    }

    fn wait(&mut self) {
        let time = self.random.pick(&[50, 600, 5000]);
        self.note(format!("wait {time} ms"));
        self.app.advance(Duration::from_millis(time));
    }

    fn change(&mut self) {
        let change = Change::random(&mut self.random);
        self.note(format!("{change:?}"));
        let before = self.app.focused_name();
        self.app.change(|| change.apply());

        // What is typed next must not go into a field that nobody chose. A dialog may choose its
        // first field.
        if !self.dialog_is_open()
            && let Some(field) = self.app.focused().filter(is_field)
        {
            let chosen = [&before, &self.on_page];
            assert!(
                chosen.contains(&&Some(field.name.clone())),
                "the keyboard went from {before:?} to {field}"
            );
        }
    }

    fn hold_key_during_change(&mut self) {
        let key = self.random.pick(&["enter", "space"]);
        let change = Change::random(&mut self.random);
        self.note(format!("hold {key} during {change:?}"));
        let on_count = self.count_has_keyboard();
        let before = COUNT.get();

        let keystroke = Keystroke::parse(key).expect("a key");
        let window = self.app.context().window_handle();
        let context = self.app.context();
        context.dispatch_keystroke(window, keystroke.clone());
        self.app.change(|| change.apply());
        self.app.context().update(|window, cx| {
            window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
        });
        self.app.change(|| ());

        if on_count && self.count_has_keyboard() {
            assert_eq!(COUNT.get(), before + 1, "a held key counts once");
        } else {
            assert!(COUNT.get() <= before + u32::from(on_count), "presses");
        }
    }

    /// What is true after every action.
    fn check(&mut self) {
        let tree = self.app.tree();
        let named = |name: &str| tree.iter().find(|entry| entry.name == name);
        for (field, value) in [("Name", NAME.get()), ("Notes", NOTES.get())] {
            if let Some(shown) = named(field).filter(|entry| is_field(entry)) {
                assert_eq!(shown.value.as_deref().unwrap_or_default(), value, "{field}");
            }
        }
        if let Some(agree) = named("Agree") {
            assert_eq!(agree.checked, Some(AGREE.get()), "Agree");
        }

        let focused = tree.iter().find(|entry| entry.focused);
        if tree.iter().any(|entry| entry.role == "Dialog") {
            assert!(
                focused.is_none_or(in_dialog),
                "the keyboard left the dialog for {}",
                focused.expect("something has it")
            );
        } else {
            self.on_page = focused.map(|entry| entry.name.clone());
        }
    }

    /// Escape closes what is open, Tab reaches what is always there, and no task keeps a value.
    fn finish(mut self) {
        self.note("finish".to_string());
        for _ in 0..6 {
            self.app.press("escape");
        }
        assert!(!self.dialog_is_open(), "Escape leaves a dialog open");
        self.app.advance(Duration::from_secs(10));
        self.app.change(|| {
            DISABLED.set(false);
            // Fewer stops of Tab take less time.
            ROWS.update(|rows| rows.truncate(2));
            TAB.set(0);
        });
        for key in ["tab", "shift-tab"] {
            let mut missing = vec!["Count", "Name", "Agree", "Loud", "End"];
            for _ in 0..150 {
                self.app.press(key);
                let focused = self.app.focused_name();
                missing.retain(|name| focused.as_deref() != Some(name));
                if missing.is_empty() {
                    break;
                }
            }
            assert!(missing.is_empty(), "{key} never reaches {missing:?}");
        }
        assert_eq!(self.app.values_kept_for_tasks(), 0);
    }
}

fn from_env(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |value| value.parse().expect("a number"))
}

#[test]
fn nothing_breaks_when_the_page_is_used_at_random() {
    let (first, runs) = (from_env("SEED", 1), from_env("RUNS", 4));
    let actions = from_env("ACTIONS", 20);
    let run = |seed| {
        let mut user = User::new(seed);
        for _ in 0..actions {
            user.act();
        }
        user.finish();
    };
    // Each run has a thread, and so atoms, of its own.
    let seeds: Vec<u64> = (first..first + runs).collect();
    for seeds in seeds.chunks(4) {
        std::thread::scope(|scope| {
            for &seed in seeds {
                scope.spawn(move || run(seed));
            }
        });
    }
}
