//! The apps in plain GPUI. With `cached`, every repeated part and panel of a known size is a cached view.

mod data;
mod driver;
mod platform;
mod shared;

use data::*;
use driver::{FONT, HEIGHT, WIDTH, is_target, probe, starter};
use gpui::{
    AnyElement, App, AppContext, Bounds, ClickEvent, Context, Div, Entity, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, Role, SharedString, Stateful,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, WindowBounds, WindowOptions, div,
    point, prelude::FluentBuilder, px, rgb, size, uniform_list,
};
use gpui_base::input::{InputEvent, InputState};
use shared::{Action, CARD, Case, MESSAGE, METRIC, Mode, TODO, note, note_item, setup};
use std::cell::RefCell;

const LINE: u32 = 0xe4e4e7;
const MUTED: u32 = 0x71717a;
const PANEL: u32 = 0xf4f4f5;
const GREEN: u32 = 0x15803d;
const RED: u32 = 0xb91c1c;
const WHITE: u32 = 0xffffff;

thread_local! {
    static ROOT: RefCell<Option<Entity<Root>>> = const { RefCell::new(None) };
}

fn main() {
    driver::start("gpui", act);
    #[cfg(not(target_family = "wasm"))]
    let application = gpui_platform::application();
    #[cfg(target_family = "wasm")]
    let application = gpui_platform::single_threaded_web();
    application.run(|cx: &mut App| {
        #[cfg(target_family = "wasm")]
        cx.text_system()
            .add_fonts(vec![
                include_bytes!("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf").as_slice().into(),
                include_bytes!("/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf").as_slice().into(),
            ])
            .expect("add fonts");
        // GPUI has no text field. This is the one that RustyUI uses too.
        gpui_base::init(cx);
        cx.set_global(Palette::LIGHT);
        let bounds = Bounds { origin: point(px(0.), px(0.)), size: size(px(WIDTH), px(HEIGHT)) };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        cx.open_window(options, |window, cx| {
            let root = cx.new(|cx| Root::new(window, cx));
            ROOT.set(Some(root.clone()));
            root
        })
        .detach();
        cx.activate(true);
    });
}

struct Root {
    shown: bool,
    screen: Screen,
}

enum Screen {
    Todo(Entity<TodoApp>),
    Board(Entity<Board>),
    Trading(Entity<Trading>),
    Chat(Entity<Chat>),
    Dashboard(Entity<Dashboard>),
}

impl Root {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let screen = match setup().case {
            Case::Todo => Screen::Todo(cx.new(TodoApp::new)),
            Case::Board => Screen::Board(cx.new(Board::new)),
            Case::Trading => Screen::Trading(cx.new(Trading::new)),
            Case::Chat => Screen::Chat(cx.new(|cx| Chat::new(window, cx))),
            Case::Dashboard => Screen::Dashboard(cx.new(Dashboard::new)),
        };
        Self { shown: setup().mode != Mode::Run, screen }
    }
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(WHITE))
            .text_color(rgb(0x18181b))
            .font_family(FONT)
            .text_size(px(14.))
            .when(self.shown, |it| match &self.screen {
                Screen::Todo(app) => it.child(app.clone()),
                Screen::Board(app) => it.child(app.clone()),
                Screen::Trading(app) => it.child(app.clone()),
                Screen::Chat(app) => it.child(app.clone()),
                Screen::Dashboard(app) => it.child(app.clone()),
            })
            .child(starter())
    }
}

fn act(action: Action, window: &mut Window, cx: &mut App) {
    let root = ROOT.with_borrow(|root| root.clone().expect("the window is open"));
    if let Action::Show(shown) = action {
        return root.update(cx, |root, cx| {
            root.shown = shown;
            cx.notify();
        });
    }
    match &root.read(cx).screen {
        Screen::Todo(app) => app.clone().update(cx, |app, cx| match action {
            Action::Toggle => {
                let todo = app.todos.iter().find(|todo| todo.read(cx).id == TODO).cloned();
                todo.expect("the todo").update(cx, |todo, cx| todo.toggle(cx));
            }
            Action::FilterTodos => {
                app.only_open = !app.only_open;
                cx.notify();
            }
            Action::AddOrRemove if app.todos.len() == TODOS as usize => {
                let todo = app.make(TODOS, false, cx);
                app.todos.insert(0, todo);
                cx.notify();
            }
            Action::AddOrRemove => app.remove(TODOS, cx),
            _ => unreachable!(),
        }),
        Screen::Board(app) => app.clone().update(cx, |app, cx| match action {
            Action::Edit => {
                let card = app.columns.iter().flatten().find(|card| card.read(cx).id == CARD).cloned();
                card.expect("the card").update(cx, |card, cx| card.edit(cx));
            }
            Action::Move => app.move_on(CARD, cx),
            Action::FilterCards => {
                app.only_matches = !app.only_matches;
                cx.notify();
            }
            Action::Drag => {
                app.sidebar += 1;
                cx.notify();
            }
            _ => unreachable!(),
        }),
        Screen::Trading(app) => app.clone().update(cx, |app, cx| match action {
            Action::Tick => app.set_tick(app.tick + 1, cx),
            Action::Sort => app.quotes.update(cx, |quotes, cx| {
                quotes.by_price = !quotes.by_price;
                sort(&mut quotes.order, quotes.by_price, quotes.tick);
                cx.notify();
            }),
            Action::Unsort => app.quotes.update(cx, |quotes, cx| {
                quotes.order = (0..STOCKS).collect();
                cx.notify();
            }),
            _ => unreachable!(),
        }),
        Screen::Chat(app) => {
            let message = app.read(cx).feed.read(cx).0[MESSAGE as usize].clone();
            message.update(cx, |message, cx| {
                message.words += 2;
                cx.notify();
            });
        }
        Screen::Dashboard(app) => app.clone().update(cx, |app, cx| match action {
            Action::Metric => app.groups[(METRIC / METRICS) as usize].update(cx, |group, cx| {
                group.changes[(METRIC % METRICS) as usize] += 1;
                cx.notify();
            }),
            Action::Progress => {
                app.progress = (app.progress + 1) % 200;
                cx.notify();
            }
            Action::Theme => {
                let dark = cx.global::<Palette>().dark;
                cx.set_global(if dark { Palette::LIGHT } else { Palette::DARK });
                window.refresh();
            }
            _ => unreachable!(),
        }),
    }
}

/// A view, cached at a size that is given here because a cached view is not measured.
fn place<T: Render>(view: &Entity<T>, style: impl FnOnce(StyleRefinement) -> StyleRefinement) -> AnyElement {
    if setup().cached {
        view.clone().cached(style(StyleRefinement::default())).into_any_element()
    } else {
        view.clone().into_any_element()
    }
}

/// A small button with what an HTML button and RustyUI's have too: Tab, a focus ring, hover.
fn button(label: &'static str, click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Stateful<Div> {
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .flex()
        .flex_none()
        .items_center()
        .h(px(24.))
        .px(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(rgb(LINE))
        .bg(rgb(PANEL))
        .cursor_pointer()
        .hover(|it| it.bg(rgb(0xe4e4e7)))
        .active(|it| it.bg(rgb(0xd4d4d8)))
        .focus_visible(|it| it.border_color(rgb(0x2563eb)))
        .on_click(click)
        .child(label)
}

fn bar() -> Div {
    div().flex().flex_none().items_center().gap(px(8.)).h(px(48.)).px(px(16.))
}

fn muted(text: impl Into<SharedString>) -> Div {
    div().text_color(rgb(MUTED)).child(text.into())
}

fn bold(text: impl Into<SharedString>) -> Div {
    div().font_weight(FontWeight::BOLD).child(text.into())
}

fn area(id: &'static str) -> Stateful<Div> {
    div().id(id).flex().flex_col().min_h_0().overflow_y_scroll()
}

// Todo

struct TodoApp {
    todos: Vec<Entity<Todo>>,
    only_open: bool,
}

struct Todo {
    id: u32,
    done: bool,
    app: gpui::WeakEntity<TodoApp>,
}

impl TodoApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut app = Self { todos: Vec::new(), only_open: false };
        app.todos = (0..TODOS).map(|id| app.make(id, id % 3 == 0, cx)).collect();
        app
    }

    fn make(&self, id: u32, done: bool, cx: &mut Context<Self>) -> Entity<Todo> {
        let app = cx.weak_entity();
        let todo = cx.new(|_| Todo { id, done, app });
        cx.observe(&todo, |_, _, cx| cx.notify()).detach();
        todo
    }

    fn remove(&mut self, id: u32, cx: &mut Context<Self>) {
        self.todos.retain(|todo| todo.read(cx).id != id);
        cx.notify();
    }
}

impl Todo {
    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.done = !self.done;
        cx.notify();
    }
}

impl Render for TodoApp {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let left = self.todos.iter().filter(|todo| !todo.read(cx).done).count();
        let shown: Vec<_> =
            self.todos.iter().filter(|todo| !self.only_open || !todo.read(cx).done).collect();
        note("todos", shown.len() as i64);
        let rows = shown.into_iter().map(|todo| place(todo, |it| it.w_full().h(px(40.)).flex_none()));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(bar().gap(px(12.)).child(bold("Todos")).child(muted(format!("{left} left"))))
            .child(
                bar()
                    .h(px(40.))
                    .child(button("All", cx.listener(|app, _, _, cx| {
                        app.only_open = false;
                        cx.notify();
                    })))
                    .child(button("Open", cx.listener(|app, _, _, cx| {
                        app.only_open = true;
                        cx.notify();
                    })))
                    .child(button("Clear done", cx.listener(|app, _, _, cx| {
                        app.todos.retain(|todo| !todo.read(cx).done);
                        cx.notify();
                    }))),
            )
            .child(area("todos").flex_1().children(rows))
    }
}

impl Render for Todo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        note_item(id);
        if is_target(id) {
            note("todo", self.done.into());
        }
        div()
            .flex()
            .flex_none()
            .w_full()
            .items_center()
            .gap(px(8.))
            .h(px(40.))
            .px(px(16.))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(button(if self.done { "Done" } else { "Open" }, cx.listener(|todo, _, _, cx| todo.toggle(cx))))
            .child(div().flex_1().truncate().when(self.done, |it| it.line_through()).child(title(id)))
            .child(muted(due(id)))
            .child(button("Delete", cx.listener(move |todo, _, _, cx| {
                todo.app.update(cx, |app, cx| app.remove(id, cx)).ok();
            })))
    }
}

// Board

struct Board {
    columns: Vec<Vec<Entity<Card>>>,
    only_matches: bool,
    /// Steps of the divider.
    sidebar: i32,
}

struct Card {
    id: u32,
    edits: u32,
    column: usize,
    board: gpui::WeakEntity<Board>,
}

impl Board {
    fn new(cx: &mut Context<Self>) -> Self {
        let board = cx.weak_entity();
        let mut columns: Vec<Vec<_>> = vec![Vec::new(); COLUMNS];
        for id in 0..CARDS {
            let (column, board) = (id as usize % COLUMNS, board.clone());
            columns[column].push(cx.new(|_| Card { id, edits: 0, column, board }));
        }
        Self { columns, only_matches: false, sidebar: 0 }
    }

    /// Moves a card to the top of the next column, or from the second back to the first.
    fn move_on(&mut self, id: u32, cx: &mut Context<Self>) {
        let place = self.columns.iter().enumerate().find_map(|(at, column)| {
            column.iter().position(|card| card.read(cx).id == id).map(|index| (at, index))
        });
        if let Some((at, index)) = place {
            let card = self.columns[at].remove(index);
            let to = if at == 1 { 0 } else { at + 1 };
            card.update(cx, |card, cx| {
                card.column = to;
                cx.notify();
            });
            self.columns[to].insert(0, card);
            cx.notify();
        }
    }
}

impl Card {
    fn edit(&mut self, cx: &mut Context<Self>) {
        self.edits += 1;
        cx.notify();
    }
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown: Vec<Vec<_>> = self
            .columns
            .iter()
            .map(|column| {
                let keep = |card: &&Entity<Card>| !self.only_matches || matches(card.read(cx).id);
                column.iter().filter(keep).collect()
            })
            .collect();
        let count: usize = shown.iter().map(Vec::len).sum();
        let width = sidebar(self.sidebar);
        note("cards", count as i64);
        note("sidebar", width.into());
        let columns = shown.into_iter().enumerate().map(|(at, cards)| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .rounded(px(8.))
                .bg(rgb(PANEL))
                .child(
                    bar()
                        .h(px(32.))
                        .px(px(8.))
                        .child(bold(COLUMN_NAMES[at]).flex_1())
                        .child(muted(cards.len().to_string())),
                )
                .child(
                    area(COLUMN_NAMES[at]).flex_1().gap(px(8.)).p(px(8.)).children(
                        cards.into_iter().map(|card| place(card, |it| it.w_full().h(px(128.)).flex_none())),
                    ),
                )
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                bar()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(bold("Sprint board"))
                    .child(muted(format!("{count} cards")))
                    .children(["Filter", "Group", "Sort", "Share", "Export", "New card"].map(|it| button(it, |_, _, _| {}))),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(area("projects").flex_none().w(px(width as f32)).bg(rgb(PANEL)).children((0..PROJECTS).map(project)))
                    .child(div().flex().flex_1().min_w_0().gap(px(8.)).p(px(8.)).children(columns)),
            )
    }
}

fn project(id: u32) -> Div {
    bar()
        .h(px(32.))
        .px(px(12.))
        .child(div().flex_1().child(format!("Project {id}")))
        .child(muted((id * 7 % 50).to_string()))
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        note_item(id);
        if is_target(id) {
            note("card", self.edits.into());
            note("column", self.column as i64);
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .gap(px(6.))
            .p(px(8.))
            .h(px(128.))
            .overflow_hidden()
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(WHITE))
            .child(bold(format!("{} v{}", title(id), self.edits)).truncate())
            .child(muted(description(id)).truncate())
            .child(div().flex().gap(px(4.)).children(
                (0..3).map(|n| div().px(px(6.)).rounded(px(4.)).bg(rgb(LINE)).child(tag(id, n))),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(div().flex_1().child(person(id)))
                    .child(muted(points(id)))
                    .child(button("Edit", cx.listener(|card, _, _, cx| card.edit(cx))))
                    .child(button("Move", cx.listener(move |card, _, window, cx| {
                        // The board updates this card, so wait until this update is over.
                        let board = card.board.clone();
                        window.defer(cx, move |_, cx| {
                            board.update(cx, |board, cx| board.move_on(id, cx)).ok();
                        });
                    }))),
            )
    }
}

// Trading

struct Trading {
    tick: u64,
    watchlist: Entity<Watchlist>,
    quotes: Entity<Quotes>,
    trades: Entity<Trades>,
}

struct Watchlist(u64);
struct Trades(u64);

struct Quotes {
    tick: u64,
    order: Vec<u32>,
    by_price: bool,
}

impl Trading {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            tick: FIRST_TICK,
            watchlist: cx.new(|_| Watchlist(FIRST_TICK)),
            quotes: cx.new(|_| Quotes { tick: FIRST_TICK, order: (0..STOCKS).collect(), by_price: false }),
            trades: cx.new(|_| Trades(FIRST_TICK)),
        }
    }

    fn set_tick(&mut self, tick: u64, cx: &mut Context<Self>) {
        self.tick = tick;
        self.watchlist.update(cx, |it, cx| {
            it.0 = tick;
            cx.notify();
        });
        self.quotes.update(cx, |it, cx| {
            it.tick = tick;
            cx.notify();
        });
        self.trades.update(cx, |it, cx| {
            it.0 = tick;
            cx.notify();
        });
        cx.notify();
    }
}

fn change_text(id: u32, tick: u64) -> Div {
    let change = change(id, tick);
    div().text_color(rgb(if change < 0. { RED } else { GREEN })).child(format!("{change:.2}%"))
}

impl Render for Trading {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tick = self.tick;
        note("tick", tick as i64);
        let tiles = (0..TILES).map(|id| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(2.))
                .p(px(8.))
                .h(px(84.))
                .rounded(px(6.))
                .border_1()
                .border_color(rgb(LINE))
                .child(muted(symbol(id)))
                .child(bold(format!("{:.2}", price(id, tick))))
                .child(change_text(id, tick))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                bar()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(bold("Markets"))
                    .child(muted(format!("Tick {tick}")))
                    .children(["1D", "1W", "1M", "1Y", "Alerts", "Export"].map(|it| button(it, |_, _, _| {}))),
            )
            .child(div().flex().flex_none().gap(px(8.)).p(px(8.)).children(tiles))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(div().flex_none().w(px(220.)).h_full().child(place(&self.watchlist, |it| it.size_full())))
                    .child(div().flex_1().min_w_0().h_full().child(place(&self.quotes, |it| it.size_full())))
                    .child(div().flex_none().w(px(260.)).h_full().child(place(&self.trades, |it| it.size_full()))),
            )
    }
}

impl Render for Watchlist {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tick = self.0;
        area("watchlist").size_full().bg(rgb(PANEL)).children((0..WATCHED).map(|id| {
            bar()
                .h(px(28.))
                .px(px(8.))
                .child(div().flex_1().child(symbol(id)))
                .child(format!("{:.2}", price(id, tick)))
                .child(change_text(id, tick))
        }))
    }
}

impl Render for Trades {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tick = self.0;
        area("trades").size_full().bg(rgb(PANEL)).children(
            (0..TRADES).map(|n| bar().h(px(24.)).px(px(8.)).child(div().truncate().child(trade(tick - n)))),
        )
    }
}

impl Render for Quotes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let names = ["Symbol", "Change", "Price", "Bid", "Ask", "Volume", "High", "Low", "Open", "Cap"];
        note("first row", self.order[0].into());
        let rows = cx.processor(|quotes: &mut Self, range: std::ops::Range<usize>, _, _| {
            quotes.order[range].iter().map(|id| quote(*id, quotes.tick)).collect::<Vec<_>>()
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                bar()
                    .gap(px(0.))
                    .h(px(32.))
                    .px(px(8.))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .children(names.map(|name| bold(name).flex_1())),
            )
            .child(uniform_list("quotes", self.order.len(), rows).flex_1().min_h_0())
    }
}

fn quote(id: u32, tick: u64) -> Div {
    note_item(id);
    div()
        .flex()
        .w_full()
        .items_center()
        .h(px(28.))
        .px(px(8.))
        .border_b_1()
        .border_color(rgb(LINE))
        .child(div().flex_1().child(symbol(id)))
        .child(change_text(id, tick).flex_1())
        .children(cells(id, tick).map(|cell| div().flex_1().child(cell)))
}

// Chat

struct Chat {
    channels: Entity<Channels>,
    feed: Entity<Feed>,
    composer: Entity<Composer>,
}

struct Channels;

struct Feed(Vec<Entity<Message>>);

struct Message {
    id: u32,
    words: u32,
}

struct Composer {
    editor: Entity<InputState>,
    letters: usize,
}

impl Chat {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let messages = (0..MESSAGES).map(|id| cx.new(|_| Message { id, words: words(id) })).collect();
        let editor = cx.new(|cx| InputState::new(window, cx));
        let composer = cx.new(|cx| {
            cx.subscribe(&editor, |composer: &mut Composer, editor, event, cx| {
                if matches!(event, InputEvent::Change) {
                    composer.letters = editor.read(cx).value().len();
                    cx.notify();
                }
            })
            .detach();
            Composer { editor, letters: 0 }
        });
        Self { channels: cx.new(|_| Channels), feed: cx.new(|_| Feed(messages)), composer }
    }
}

impl Render for Chat {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .child(div().flex_none().w(px(200.)).h_full().child(place(&self.channels, |it| it.size_full())))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().flex_1().min_h_0().child(place(&self.feed, |it| it.size_full())))
                    .child(self.composer.clone()),
            )
    }
}

impl Render for Channels {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        area("channels").size_full().bg(rgb(PANEL)).children((0..CHANNELS).map(project))
    }
}

impl Render for Feed {
    /// The height of a message follows from its text, so a message cannot be cached: only the feed.
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        area("feed").size_full().children(self.0.iter().cloned())
    }
}

impl Render for Message {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let id = self.id;
        note_item(id);
        div()
            .flex()
            .flex_none()
            .gap(px(8.))
            .w(px(720.))
            .px(px(16.))
            .py(px(8.))
            .when(is_target(id), |it| {
                note("words", self.words.into());
                it.child(probe("message y"))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .rounded(px(16.))
                    .bg(rgb(LINE))
                    .child(&person(id)[..1]),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().flex().gap(px(8.)).child(bold(person(id))).child(muted(due(id))))
                    .child(body(id, self.words)),
            )
    }
}

impl Render for Composer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        note("draft", self.letters as i64);
        bar()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .h(px(36.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(rgb(LINE))
                    .cursor_text()
                    .child(self.editor.clone()),
            )
            .child(muted(format!("{} letters", self.letters)))
            .child(button("Send", |_, _, _| {}))
    }
}

// Dashboard

#[derive(Clone, Copy)]
struct Palette {
    dark: bool,
    page: u32,
    panel: u32,
    line: u32,
    text: u32,
    muted: u32,
}

impl gpui::Global for Palette {}

impl Palette {
    const LIGHT: Self = Self { dark: false, page: WHITE, panel: PANEL, line: LINE, text: 0x18181b, muted: MUTED };
    const DARK: Self =
        Self { dark: true, page: 0x18181b, panel: 0x27272a, line: 0x3f3f46, text: 0xfafafa, muted: 0xa1a1aa };
}

struct Dashboard {
    groups: Vec<Entity<Group>>,
    progress: u32,
}

struct Group {
    id: u32,
    changes: [u32; METRICS as usize],
}

impl Dashboard {
    fn new(cx: &mut Context<Self>) -> Self {
        let groups = (0..SECTIONS * PANELS * GROUPS)
            .map(|id| cx.new(|_| Group { id, changes: [0; METRICS as usize] }))
            .collect();
        Self { groups, progress: 0 }
    }
}

fn section(id: u32, panels: impl Iterator<Item = Div>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(8.))
        .child(bold(format!("Region {id}")))
        .child(area("panels").id(("panels", id as usize)).flex_1().gap(px(8.)).children(panels))
}

fn panel(id: u32, colors: Palette, groups: impl Iterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(8.))
        .p(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(colors.line))
        .bg(rgb(colors.panel))
        .child(bold(format!("Service {id}")))
        .children(groups)
}

const GROUP: f32 = (24 + 24 * METRICS + 18) as f32;

impl Render for Dashboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = *cx.global::<Palette>();
        note("dark", colors.dark.into());
        note("progress", self.progress.into());
        let mut groups = self.groups.chunks(GROUPS as usize);
        let sections = (0..SECTIONS).map(|id| {
            section(id, groups.by_ref().take(PANELS as usize).enumerate().map(|(at, groups)| {
                let groups = groups.iter().map(|it| place(it, |it| it.w_full().h(px(GROUP)).flex_none()));
                panel(id * PANELS + at as u32, colors, groups)
            }))
        });
        let sections: Vec<_> = sections.collect();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors.page))
            .text_color(rgb(colors.text))
            .child(
                bar()
                    .child(bold("Service health"))
                    .child(
                        div().flex().w(px(200.)).h(px(8.)).bg(rgb(colors.line)).child(
                            div().flex_none().w(px(self.progress as f32)).h(px(8.)).bg(rgb(GREEN)),
                        ),
                    )
                    .children(["1h", "1d", "Theme"].map(|it| {
                        button(it, |_, _, _| {}).bg(rgb(colors.panel)).border_color(rgb(colors.line))
                    })),
            )
            .child(div().flex().flex_1().min_h_0().gap(px(8.)).p(px(8.)).children(sections))
    }
}

impl Render for Group {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = *cx.global::<Palette>();
        let rows = self.changes.iter().zip(self.id * METRICS..).map(|(changes, id)| {
            note_item(id);
            if is_target(id) {
                note("metric", (*changes).into());
            }
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(24.))
                .child(div().flex_1().child(format!("Metric {id}")))
                .child(bold(metric(id, *changes)))
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .h(px(GROUP))
            .p(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(colors.line))
            .bg(rgb(colors.page))
            .child(div().flex().items_center().h(px(24.)).text_color(rgb(colors.muted)).child(format!("Host {}", self.id)))
            .children(rows)
    }
}
