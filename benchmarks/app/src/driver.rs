//! Does the actions of an app, times each until its frame is computed, and checks what was rendered.

use crate::{
    data,
    platform,
    shared::{Action, CARD, Case, Mode, TODO, seen, set_setup, setup, Setup},
};
use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, InputEvent, IntoElement, ScrollDelta, ScrollEvent,
    Styled, Window, canvas, font, point, px,
};
use std::{
    cell::Cell,
    future::Future,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll},
};
use web_time::Instant;

pub const WIDTH: f32 = 1440.;
pub const HEIGHT: f32 = 900.;
pub const FONT: &str = "Liberation Sans";
const ROW: f32 = 28.;
const WARM: usize = 40;
const WARM_OPEN: usize = 10;

/// Changes the state of the app, as an event handler would.
type Act = fn(Action, &mut Window, &mut App);

thread_local! {
    static STARTED: Cell<bool> = const { Cell::new(false) };
    static IMPL: Cell<Option<(&'static str, Act)>> = const { Cell::new(None) };
}

/// Reads the arguments. The app then starts with everything shown, or empty before timed runs.
pub fn start(name: &'static str, act: Act) {
    platform::init();
    let args = platform::args();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let case = match args[0] {
        "todo" => Case::Todo,
        "board" => Case::Board,
        "trading" => Case::Trading,
        other => panic!("unknown app {other}"),
    };
    let mode = match args[1] {
        "run" => Mode::Run,
        "idle" => Mode::Idle,
        "first-frame" => Mode::FirstFrame,
        other => panic!("unknown mode {other}"),
    };
    let cached = args.get(2) == Some(&"cached");
    set_setup(Setup { case, cached, mode });
    IMPL.set(Some((if cached { "gpui_cached" } else { name }, act)));
}

/// An element of no size that starts the run once the window has drawn.
pub fn starter() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, (), window, cx| {
            if STARTED.replace(true) {
                return;
            }
            let window_handle = window.window_handle();
            match setup().mode {
                Mode::Idle => {}
                Mode::Run => cx.spawn(async move |cx: &mut AsyncApp| run(window_handle, cx).await).detach(),
                // The first call comes before the first frame is presented, the second after.
                Mode::FirstFrame => window.on_next_frame(|window, _| {
                    window.refresh();
                    window.on_next_frame(|_, cx| {
                        platform::log(&format!("FIRST {:.1}", platform::since_start()));
                        platform::done(cx);
                    });
                }),
            }
        },
    )
    .absolute()
}

/// Lets the tasks that are already queued run. RustyUI tells GPUI about writes from such a task.
struct Yield(bool);

impl Future for Yield {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            return Poll::Ready(());
        }
        self.0 = true;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

struct Driver {
    window: AnyWindowHandle,
    name: &'static str,
    act: Act,
}

impl Driver {
    /// From the change of state until the frame is computed, in milliseconds.
    async fn sample(&self, cx: &mut AsyncApp, change: impl FnOnce(&mut Window, &mut App)) -> f64 {
        seen(|seen| {
            seen.draw += 1;
            seen.items.clear();
        });
        let start = Instant::now();
        cx.update_window(self.window, |_, window, cx| change(window, cx)).expect("an open window");
        Yield(false).await;
        cx.update_window(self.window, |_, window, cx| {
            let arena = window.draw(cx);
            let time = start.elapsed().as_secs_f64() * 1000.;
            arena.clear(cx);
            time
        })
        .expect("an open window")
    }

    async fn act(&self, cx: &mut AsyncApp, action: Action) -> f64 {
        let act = self.act;
        self.sample(cx, move |window, cx| act(action, window, cx)).await
    }

    async fn wheel(&self, cx: &mut AsyncApp, down: f32) -> f64 {
        self.sample(cx, move |window, cx| {
            let event = ScrollEvent {
                position: point(px(WIDTH / 2.), px(HEIGHT * 0.6)),
                delta: ScrollDelta::Pixels(point(px(0.), px(-down))),
                ..ScrollEvent::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
        })
        .await
    }

    /// Draws until what follows from the last change, such as a scrollbar, is done.
    async fn settle(&self, cx: &mut AsyncApp) {
        for _ in 0..3 {
            self.sample(cx, |_, _| {}).await;
        }
    }

    fn report(&self, action: &str, samples: &[f64]) {
        let mut sorted = samples.to_vec();
        sorted.sort_by(f64::total_cmp);
        let n = sorted.len();
        platform::log(&format!(
            r#"RESULT {{"impl":"{}","platform":"{}","case":"{}","action":"{action}","median_ms":{:.4},"p95_ms":{:.4},"samples":{n},"items_rendered":{}}}"#,
            self.name,
            platform::NAME,
            format!("{:?}", setup().case).to_lowercase(),
            (sorted[(n - 1) / 2] + sorted[n / 2]) / 2.,
            sorted[(n * 95).div_ceil(100) - 1],
            seen(|seen| seen.items.len()),
        ));
    }

    /// One action many times. `value` is what it must change on screen each time.
    async fn many(&self, cx: &mut AsyncApp, name: &str, action: Action, value: &'static str, count: usize) {
        let mut samples = Vec::new();
        for round in 0..WARM + count {
            let old = shown(value).1;
            let time = self.act(cx, action).await;
            let (draw, new) = shown(value);
            assert_eq!(draw, seen(|seen| seen.draw), "{name}: {value} was rendered");
            assert_ne!(new, old, "{name}: {value} changed");
            if round >= WARM {
                samples.push(time);
            }
        }
        self.report(name, &samples);
    }
}

fn shown(value: &'static str) -> (u64, i64) {
    seen(|seen| seen.values.get(value).copied()).unwrap_or_else(|| panic!("{value} never rendered"))
}

/// Stops if the text system only pretends to measure text.
fn check_text(cx: &App) {
    let text = cx.text_system();
    let id = text.resolve_font(&font(FONT));
    let advance = |letter| f32::from(text.advance(id, px(14.), letter).expect("a glyph").width);
    // The real widths in Liberation Sans, so this also stops on another font.
    assert!((advance('i') - 3.11).abs() < 0.05, "advance of i is {}", advance('i'));
    assert!((advance('W') - 13.21).abs() < 0.05, "advance of W is {}", advance('W'));
}

async fn run(window: AnyWindowHandle, cx: &mut AsyncApp) {
    platform::quiet();
    let (name, act) = IMPL.get().expect("set in start");
    let driver = Driver { window, name, act };
    cx.update(|cx| check_text(cx));
    let ran = Rc::new(Cell::new(false));
    let flag = ran.clone();
    cx.spawn(async move |_| flag.set(true)).detach();
    Yield(false).await;
    assert!(ran.get(), "queued tasks do not run in order");

    let (open_count, count) = (15, 50);
    let mut samples = Vec::new();
    for round in 0..WARM_OPEN + open_count {
        driver.act(cx, Action::Show(false)).await;
        driver.settle(cx).await;
        let time = driver.act(cx, Action::Show(true)).await;
        let items = seen(|seen| seen.items.len());
        let least = match setup().case {
            Case::Todo => data::TODOS as usize,
            Case::Board => data::CARDS as usize,
            Case::Trading => 20,
        };
        assert!(items >= least, "{items} items rendered");
        if round >= WARM_OPEN {
            samples.push(time);
        }
    }
    driver.report("open", &samples);
    driver.settle(cx).await;

    match setup().case {
        Case::Todo => {
            driver.many(cx, "toggle one", Action::Toggle, "todo", count).await;
            driver.many(cx, "add or delete one", Action::AddOrRemove, "todos", count).await;
            driver.many(cx, "switch filter", Action::FilterTodos, "todos", count).await;
        }
        Case::Board => {
            driver.many(cx, "edit one card", Action::Edit, "card", count).await;
            driver.many(cx, "move one card", Action::Move, "column", count).await;
            driver.many(cx, "filter cards", Action::FilterCards, "cards", count).await;
        }
        Case::Trading => {
            driver.many(cx, "live price tick", Action::Tick, "tick", count).await;
            driver.many(cx, "sort 10,000 rows", Action::Sort, "first row", count).await;
            driver.act(cx, Action::Unsort).await;
            driver.settle(cx).await;
            scroll(&driver, cx, count).await;
        }
    }
    cx.update(platform::done);
}

async fn scroll(driver: &Driver, cx: &mut AsyncApp, count: usize) {
    let highest = || seen(|seen| seen.items.iter().copied().max().unwrap_or(0));
    driver.wheel(cx, ROW * 10.).await;
    let mut last = highest();
    let mut samples = Vec::new();
    for round in 0..WARM + count {
        let time = driver.wheel(cx, ROW * 10.).await;
        assert_eq!(highest(), last + 10, "ten rows further");
        last = highest();
        if round >= WARM {
            samples.push(time);
        }
    }
    driver.report("scroll table", &samples);
}

/// The todo and the card that the actions change.
pub fn is_target(id: u32) -> bool {
    match setup().case {
        Case::Todo => id == TODO,
        Case::Board => id == CARD,
        Case::Trading => false,
    }
}
