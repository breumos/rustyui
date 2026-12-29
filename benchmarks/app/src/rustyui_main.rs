//! The apps as an app developer would write them with RustyUI.

mod data;
mod driver;
mod platform;
mod shared;

use data::*;
use driver::{FONT, HEIGHT, WIDTH, is_target, probe, starter};
use rustyui::prelude::*;
use shared::{Action, CARD, Case, MESSAGE, METRIC, Mode, TODO, note, note_item, setup};

const LINE: u32 = 0xe4e4e7;
const MUTED: u32 = 0x71717a;
const PANEL: u32 = 0xf4f4f5;
const GREEN: u32 = 0x15803d;
const RED: u32 = 0xb91c1c;

static SHOWN: Atom<bool> = atom(|| true);

fn main() {
    driver::start("rustyui", act);
    THEME.update(|theme| theme.font = FONT);
    if setup().mode == Mode::Run {
        SHOWN.set(false);
    }
    app("Bench").size(WIDTH as u32, HEIGHT as u32).run(root);
}

#[widget]
fn root() -> impl View {
    let screen = when(SHOWN.get(), || match setup().case {
        Case::Todo => todo_app().view(),
        Case::Board => board_app().view(),
        Case::Trading => trading_app().view(),
        Case::Chat => chat_app().view(),
        Case::Dashboard => dashboard_app().view(),
    });
    column((screen, raw(starter()))).grow()
}

fn act(action: Action, _: &mut gpui::Window, _: &mut gpui::App) {
    match action {
        Action::Show(shown) => SHOWN.set(shown),
        Action::Toggle => toggle(TODO),
        Action::FilterTodos => ONLY_OPEN.update(|it| *it = !*it),
        Action::AddOrRemove => {
            if TODO_LIST.with(Vec::len) == TODOS as usize {
                TODO_LIST.update(|list| list.insert(0, Todo { id: TODOS, done: false }));
            } else {
                remove(TODOS);
            }
        }
        Action::Edit => edit(CARD),
        Action::Move => move_on(CARD),
        Action::FilterCards => ONLY_MATCHES.update(|it| *it = !*it),
        Action::Drag => SIDEBAR.update(|steps| *steps += 1),
        Action::Tick => TICK.update(|tick| *tick += 1),
        Action::Sort => sort_table(),
        Action::Unsort => ORDER.set((0..STOCKS).collect()),
        Action::Stream => MESSAGE_LIST.update(|list| list[MESSAGE as usize].words += 2),
        Action::Metric => CHANGES.update(|changes| changes[METRIC as usize] += 1),
        Action::Progress => PROGRESS.update(|it| *it = (*it + 1) % 200),
        Action::Theme => {
            let theme = if THEME.get().background == Theme::light().background { Theme::dark() } else { Theme::light() };
            THEME.set(Theme { font: FONT, ..theme });
        }
    }
}

// Todo

#[derive(Clone, Copy, PartialEq)]
struct Todo {
    id: u32,
    done: bool,
}

static TODO_LIST: Atom<Vec<Todo>> =
    atom(|| (0..TODOS).map(|id| Todo { id, done: id % 3 == 0 }).collect());
static ONLY_OPEN: Atom<bool> = atom(|| false);
static LEFT: Derived<usize> =
    derived(|| TODO_LIST.with(|list| list.iter().filter(|todo| !todo.done).count()));

fn toggle(id: u32) {
    TODO_LIST.update(|list| {
        if let Some(todo) = list.iter_mut().find(|todo| todo.id == id) {
            todo.done = !todo.done;
        }
    });
}

fn remove(id: u32) {
    TODO_LIST.update(|list| list.retain(|todo| todo.id != id));
}

#[widget]
fn todo_app() -> impl View {
    let mut todos = TODO_LIST.get();
    if ONLY_OPEN.get() {
        todos.retain(|todo| !todo.done);
    }
    note("todos", todos.len() as i64);

    column((
        row((text("Todos").bold(), text(f!("{LEFT} left")).color(MUTED)))
            .align(Align::Center)
            .gap(12)
            .height(48)
            .padding_x(16),
        row((
            button("All").small().on_press(|| ONLY_OPEN.set(false)),
            button("Open").small().on_press(|| ONLY_OPEN.set(true)),
            button("Clear done").small().on_press(|| TODO_LIST.update(|it| it.retain(|t| !t.done))),
        ))
        .align(Align::Center)
        .gap(8)
        .height(40)
        .padding_x(16),
        scroll(each(todos, |todo| todo.id, todo_row)).grow(),
    ))
    .grow()
}

#[widget]
fn todo_row(todo: Todo) -> impl View {
    let id = todo.id;
    note_item(id);
    if is_target(id) {
        note("todo", todo.done.into());
    }
    row((
        button(if todo.done { "Done" } else { "Open" }).small().on_press(move || toggle(id)),
        text(title(id)).truncate().grow().style_if(todo.done, |it| it.strikethrough()),
        text(due(id)).color(MUTED),
        button("Delete").small().on_press(move || remove(id)),
    ))
    .align(Align::Center)
    .gap(8)
    .height(40)
    .shrink(0)
    .padding_x(16)
    .border_bottom(1, LINE)
}

// Board

#[derive(Clone, Copy, PartialEq)]
struct Card {
    id: u32,
    edits: u32,
}

static BOARD: Atom<Vec<Vec<Card>>> = atom(|| {
    let column = |at| (0..CARDS).filter(move |id| *id as usize % COLUMNS == at);
    (0..COLUMNS).map(|at| column(at).map(|id| Card { id, edits: 0 }).collect()).collect()
});
static ONLY_MATCHES: Atom<bool> = atom(|| false);
/// Steps of the divider.
static SIDEBAR: Atom<i32> = atom(|| 0);

fn edit(id: u32) {
    BOARD.update(|board| {
        if let Some(card) = board.iter_mut().flatten().find(|card| card.id == id) {
            card.edits += 1;
        }
    });
}

/// Moves a card to the top of the next column, or from the second back to the first.
fn move_on(id: u32) {
    BOARD.update(|board| {
        let place = board.iter().enumerate().find_map(|(at, column)| {
            column.iter().position(|card| card.id == id).map(|index| (at, index))
        });
        if let Some((at, index)) = place {
            let card = board[at].remove(index);
            board[if at == 1 { 0 } else { at + 1 }].insert(0, card);
        }
    });
}

fn cards_of(at: usize) -> Vec<Card> {
    let mut cards = BOARD.with(|board| board[at].clone());
    if ONLY_MATCHES.get() {
        cards.retain(|card| matches(card.id));
    }
    cards
}

#[widget]
fn board_app() -> impl View {
    let count: usize = (0..COLUMNS).map(|at| cards_of(at).len()).sum();
    let width = sidebar(SIDEBAR.get());
    note("cards", count as i64);
    note("sidebar", width.into());

    column((
        row((
            text("Sprint board").bold(),
            text(f!("{count} cards")).color(MUTED),
            each(["Filter", "Group", "Sort", "Share", "Export", "New card"], |it| *it, |it| {
                button(it).small()
            }),
        ))
        .align(Align::Center)
        .gap(8)
        .height(48)
        .padding_x(16)
        .border_bottom(1, LINE),
        row((
            scroll(each(0..PROJECTS, |id| *id, project_row)).width(width).background(PANEL),
            row(each(0..COLUMNS, |at| *at, board_column)).grow().gap(8).padding(8),
        ))
        .grow(),
    ))
    .grow()
}

#[widget]
fn project_row(id: u32) -> impl View {
    row((text(f!("Project {id}")).grow(), text(id * 7 % 50).color(MUTED)))
        .align(Align::Center)
        .height(32)
        .shrink(0)
        .padding_x(12)
}

#[widget]
fn board_column(at: usize) -> impl View {
    let cards = cards_of(at);
    column((
        row((text(COLUMN_NAMES[at]).bold().grow(), text(cards.len()).color(MUTED)))
            .align(Align::Center)
            .height(32)
            .padding_x(8),
        scroll(each(cards, |card| card.id, move |card| board_card(card, at)))
            .grow()
            .gap(8)
            .padding(8),
    ))
    .grow()
    .basis(0)
    .min_width(0)
    .radius(8)
    .background(PANEL)
}

#[widget]
fn board_card(card: Card, at: usize) -> impl View {
    let id = card.id;
    note_item(id);
    if is_target(id) {
        note("card", card.edits.into());
        note("column", at as i64);
    }
    column((
        text(f!("{title(id)} v{card.edits}")).bold().truncate(),
        text(description(id)).color(MUTED).truncate(),
        row(each(0..3_u32, |n| *n, move |n| {
            text(tag(id, n)).padding_x(6).radius(4).background(LINE)
        }))
        .gap(4),
        row((
            text(person(id)).grow(),
            text(points(id)).color(MUTED),
            button("Edit").small().on_press(move || edit(id)),
            button("Move").small().on_press(move || move_on(id)),
        ))
        .align(Align::Center)
        .gap(4),
    ))
    .gap(6)
    .padding(8)
    .height(128)
    .shrink(0)
    .overflow_hidden()
    .radius(6)
    .border(1, LINE)
    .background(WHITE)
}

// Trading

static TICK: Atom<u64> = atom(|| FIRST_TICK);
static ORDER: Atom<Vec<u32>> = atom(|| (0..STOCKS).collect());
static BY_PRICE: Atom<bool> = atom(|| false);

fn sort_table() {
    BY_PRICE.update(|it| *it = !*it);
    ORDER.update(|ids| sort(ids, BY_PRICE.get(), TICK.get()));
}

fn change_text(id: u32) -> Text {
    let change = change(id, TICK.get());
    text(f!("{change:.2}%")).color(if change < 0. { RED } else { GREEN })
}

#[widget]
fn trading_app() -> impl View {
    note("tick", TICK.get() as i64);
    column((
        row((
            text("Markets").bold(),
            text(f!("Tick {TICK}")).color(MUTED),
            each(["1D", "1W", "1M", "1Y", "Alerts", "Export"], |it| *it, |it| button(it).small()),
        ))
        .align(Align::Center)
        .gap(8)
        .height(48)
        .padding_x(16)
        .border_bottom(1, LINE),
        row(each(0..TILES, |id| *id, tile)).gap(8).padding(8),
        row((
            scroll(each(0..WATCHED, |id| *id, watched)).width(220).background(PANEL),
            quotes(),
            scroll(each(
                (0..TRADES).map(|n| TICK.get() - n),
                |n| *n,
                |n| {
                    row(text(trade(n)).truncate()).align(Align::Center).height(24).shrink(0).padding_x(8)
                },
            ))
            .width(260)
            .background(PANEL),
        ))
        .grow(),
    ))
    .grow()
}

#[widget]
fn tile(id: u32) -> impl View {
    column((
        text(symbol(id)).color(MUTED),
        text(f!("{price(id, TICK.get()):.2}")).bold(),
        change_text(id),
    ))
    .gap(2)
    .padding(8)
    .height(84)
    .grow()
    .basis(0)
    .radius(6)
    .border(1, LINE)
}

#[widget]
fn watched(id: u32) -> impl View {
    row((
        text(symbol(id)).grow(),
        text(f!("{price(id, TICK.get()):.2}")),
        change_text(id),
    ))
    .align(Align::Center)
    .gap(8)
    .height(28)
    .shrink(0)
    .padding_x(8)
}

#[widget]
fn quotes() -> impl View {
    let names = ["Symbol", "Change", "Price", "Bid", "Ask", "Volume", "High", "Low", "Open", "Cap"];
    let order = ORDER.get();
    note("first row", order[0].into());
    column((
        row(each(names, |it| *it, |it| text(it).bold().grow().basis(0)))
            .align(Align::Center)
            .height(32)
            .padding_x(8)
            .border_bottom(1, LINE),
        list(order, |id| *id, quote).grow(),
    ))
    .grow()
    .basis(0)
    .min_width(0)
}

#[widget]
fn quote(id: u32) -> impl View {
    note_item(id);
    row((
        text(symbol(id)).grow().basis(0),
        change_text(id).grow().basis(0),
        each(cells(id, TICK.get()).into_iter().enumerate(), |(at, _)| *at, |(_, cell)| {
            text(cell).grow().basis(0)
        }),
    ))
    .align(Align::Center)
    .height(28)
    .padding_x(8)
    .border_bottom(1, LINE)
}

// Chat

#[derive(Clone, Copy, PartialEq)]
struct Message {
    id: u32,
    words: u32,
}

static MESSAGE_LIST: Atom<Vec<Message>> =
    atom(|| (0..MESSAGES).map(|id| Message { id, words: words(id) }).collect());
static DRAFT: Atom<String> = atom(String::new);

#[widget]
fn chat_app() -> impl View {
    row((
        scroll(each(0..CHANNELS, |id| *id, project_row)).width(200).background(PANEL),
        column((
            scroll(each(MESSAGE_LIST.get(), |message| message.id, message)).grow(),
            composer(),
        ))
        .grow(),
    ))
    .grow()
}

#[widget]
fn message(message: Message) -> impl View {
    let id = message.id;
    note_item(id);
    let place = is_target(id).then(|| {
        note("words", message.words.into());
        raw(probe("message y"))
    });
    row((
        place,
        row(text(&person(id)[..1])).center().justify(Justify::Center).width(32).height(32).shrink(0).radius(16).background(LINE),
        column((
            row((text(person(id)).bold(), text(due(id)).color(MUTED))).gap(8),
            text(body(id, message.words)),
        ))
        .grow()
        .min_width(0),
    ))
    .gap(8)
    .width(720)
    .shrink(0)
    .padding_x(16)
    .padding_y(8)
}

#[widget]
fn composer() -> impl View {
    let letters = DRAFT.with(String::len);
    note("draft", letters as i64);
    row((
        text_field("Message", &DRAFT).hide_label().grow(),
        text(f!("{letters} letters")).color(MUTED),
        button("Send").small(),
    ))
    .align(Align::Center)
    .gap(8)
    .height(48)
    .padding_x(16)
}

// Dashboard

/// How often each metric has changed.
static CHANGES: Atom<Vec<u32>> =
    atom(|| vec![0; (SECTIONS * PANELS * GROUPS * METRICS) as usize]);
static PROGRESS: Atom<i32> = atom(|| 0);

#[widget]
fn dashboard_app() -> impl View {
    let dark = THEME.get().background != Theme::light().background;
    note("dark", dark.into());
    column((
        row((
            text("Service health").bold(),
            progress_bar(),
            each(["1h", "1d", "Theme"], |it| *it, |it| button(it).small()),
        ))
        .align(Align::Center)
        .gap(8)
        .height(48)
        .padding_x(16),
        row(each(0..SECTIONS, |id| *id, |id| {
            section(
                f!("Region {id}"),
                each(id * PANELS..(id + 1) * PANELS, |id| *id, |id| {
                    panel(
                        f!("Service {id}"),
                        each(id * GROUPS..(id + 1) * GROUPS, |id| *id, |id| {
                            group(
                                f!("Host {id}"),
                                each(id * METRICS..(id + 1) * METRICS, |id| *id, metric_row),
                            )
                        }),
                    )
                }),
            )
        }))
        .gap(8)
        .padding(8)
        .grow(),
    ))
    .background(THEME.get().background)
    .grow()
}

#[widget]
fn progress_bar() -> impl View {
    let done = PROGRESS.get();
    note("progress", done.into());
    row(row(()).width(done).height(8).background(GREEN)).width(200).height(8).background(THEME.get().border)
}

#[widget]
fn section(title: String, children: Children) -> impl View {
    column((text(title).bold(), scroll(children).gap(8).grow())).gap(8).grow().basis(0).min_width(0)
}

#[widget]
fn panel(title: String, children: Children) -> impl View {
    let theme = THEME.get();
    column((text(title).bold(), children))
        .gap(8)
        .padding(8)
        .shrink(0)
        .radius(8)
        .border(1, theme.border)
        .background(theme.surface)
}

#[widget]
fn group(title: String, children: Children) -> impl View {
    let theme = THEME.get();
    column((row(text(title).color(theme.muted_text)).align(Align::Center).height(24), column(children)))
        .padding(8)
        .height(24 + 24 * METRICS as i32 + 18)
        .shrink(0)
        .radius(6)
        .border(1, theme.border)
        .background(theme.background)
}

#[widget]
fn metric_row(id: u32) -> impl View {
    let changes = CHANGES.with(|changes| changes[id as usize]);
    note_item(id);
    if is_target(id) {
        note("metric", changes.into());
    }
    row((text(f!("Metric {id}")).grow(), text(metric(id, changes)).bold()))
        .align(Align::Center)
        .height(24)
        .shrink(0)
}
