//! benchmarks/PLAN.md in a browser, for RustyUI: mount, update_one, update_header, update_all.
//! The screen and the way a sample is taken are those of benchmarks/gpui (ruiapp.rs, driver.rs,
//! common.rs); here the clock is `performance.now()` and the output is the console.

use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, Bounds, Element, ElementId, GlobalElementId,
    InputEvent, InspectorElementId, LayoutId, Pixels, Position, ScrollDelta, ScrollEvent, Window,
    font, point, px,
};
use rustyui::prelude::*;
use rustyui_web_bench::page;
use std::{
    cell::{Cell, RefCell},
    future::Future,
    panic::Location,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll},
};
use web_time::Instant;

const ROW: f32 = 40.;

/// What the app code saw while the current drawing ran. It proves that a sample changed the screen.
#[derive(Default)]
struct Seen {
    draw: u64,
    /// For each item: the drawing that last rendered it, and the number it showed.
    items: Vec<(u64, i64)>,
    item_renders: usize,
    header: (u64, u32),
    /// Where the content of the scroll area starts and ends.
    head_y: f32,
    tail_y: f32,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::default();
    static STARTED: Cell<bool> = const { Cell::new(false) };
    /// Asked of the page once: a call to it in every item would be timed too.
    static ITEMS: usize = page::items();
    static HEADER: Cell<Option<State<u32>>> = const { Cell::new(None) };
    static IDS: Cell<Option<State<Vec<usize>>>> = const { Cell::new(None) };
    static TARGET: Cell<Option<State<i64>>> = const { Cell::new(None) };
}

fn seen<R>(f: impl FnOnce(&mut Seen) -> R) -> R {
    SEEN.with_borrow_mut(f)
}

fn items() -> usize {
    ITEMS.with(|n| *n)
}

/// The value that every item adds to its own count.
static SHARED: Atom<i64> = atom(|| 0);

#[widget]
fn item(id: usize) -> impl View {
    let count = use_state(0_i64);
    let value = count.get() + SHARED.get();
    seen(|seen| {
        seen.items[id] = (seen.draw, value);
        seen.item_renders += 1;
    });
    if id == items() / 2 {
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
    let ids = use_state_with(Vec::<usize>::new);
    HEADER.set(Some(header));
    IDS.set(Some(ids));
    seen(|seen| seen.header = (seen.draw, header.get()));

    column((
        text(f!("Header {header}")),
        scroll((
            raw(Probe::Head),
            each(ids.get(), |id| *id, item),
            raw(Probe::Tail),
        ))
        .grow(),
        raw(Probe::Last),
    ))
    .grow()
}

/// An element of no size that notes where it is. The last one also starts the scenarios.
#[derive(Clone, Copy, PartialEq)]
enum Probe {
    Head,
    Tail,
    Last,
}

impl Element for Probe {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = gpui::Style::default();
        style.size.width = px(0.).into();
        style.size.height = px(0.).into();
        if *self == Probe::Last {
            style.position = Position::Absolute;
        }
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let y = f32::from(bounds.origin.y);
        match self {
            Probe::Head => seen(|seen| seen.head_y = y),
            Probe::Tail => seen(|seen| seen.tail_y = y),
            Probe::Last if !STARTED.replace(true) => {
                let window = window.window_handle();
                cx.spawn(async move |cx: &mut AsyncApp| run(window, cx).await)
                    .detach();
            }
            Probe::Last => {}
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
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

/// From the change of state until the frame is computed, in milliseconds.
async fn sample(
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
    change: impl FnOnce(&mut Window, &mut App),
) -> f64 {
    seen(|seen| {
        seen.draw += 1;
        seen.item_renders = 0;
    });
    let start = Instant::now();
    cx.update_window(window, |_, window, cx| change(window, cx))
        .expect("the window is open");
    Yield(false).await;
    cx.update_window(window, |_, window, cx| {
        let arena = window.draw(cx);
        let total = start.elapsed().as_secs_f64() * 1000.;
        arena.clear(cx);
        total
    })
    .expect("the window is open")
}

/// Draws until what follows from the last change, such as a scrollbar, is done.
async fn settle(window: AnyWindowHandle, cx: &mut AsyncApp) {
    for _ in 0..2 {
        sample(window, cx, |_, _| {}).await;
    }
}

fn report(scenario: &str, mut samples: Vec<f64>, renders: usize) {
    samples.sort_by(f64::total_cmp);
    let count = samples.len();
    let median = (samples[(count - 1) / 2] + samples[count / 2]) / 2.;
    let p95 = samples[(count * 95).div_ceil(100) - 1];
    page::log(&format!(
        r#"RESULT {{"impl":"rustyui_web","scenario":"{scenario}","n":{},"median_ms":{median:.4},"p95_ms":{p95:.4},"samples":{count},"note":"{renders} item renders per sample"}}"#,
        items(),
    ));
}

fn set_ids(range: std::ops::Range<usize>) {
    IDS.get()
        .expect("the screen is open")
        .set(range.collect::<Vec<_>>());
}

/// Checks that the content is as high as its rows.
fn expect_rows(rows: usize) {
    let height = seen(|seen| seen.tail_y - seen.head_y);
    assert_eq!(height, rows as f32 * ROW, "the height of the content");
}

/// Stops if the text system only pretends to measure text, or if a task queued before a [`Yield`]
/// has not run after it.
async fn check(cx: &mut AsyncApp) {
    cx.update(|cx| {
        let text = cx.text_system();
        let id = text.resolve_font(&font("Liberation Sans"));
        let advance = |letter| f32::from(text.advance(id, px(14.), letter).expect("a glyph").width);
        let (thin, wide) = (advance('i'), advance('W'));
        assert!(
            thin > 0. && wide > 2. * thin,
            "fake text system: i {thin}, W {wide}"
        );
        page::log(&format!(
            "real text system: advance of i {thin:.2} px, of W {wide:.2} px"
        ));
    });
    let ran = Rc::new(Cell::new(false));
    let flag = ran.clone();
    cx.spawn(async move |_| flag.set(true)).detach();
    Yield(false).await;
    assert!(ran.get(), "queued tasks do not run in order");
}

async fn run(window: AnyWindowHandle, cx: &mut AsyncApp) {
    page::stop_frames();
    check(cx).await;
    settle(window, cx).await;
    let n = items();
    let target = n / 2;
    let (warm, count) = if n >= 5000 { (3, 30) } else { (10, 100) };

    let (mount_warm, mount_count) = if n >= 5000 { (3, 30) } else { (3, 20) };
    let mut samples = Vec::new();
    for round in 0..mount_warm + mount_count {
        let time = sample(window, cx, |_, _| set_ids(0..n)).await;
        assert_eq!(seen(|seen| seen.item_renders), n, "every item appeared");
        expect_rows(n);
        if round >= mount_warm {
            samples.push(time);
        }
        sample(window, cx, |_, _| set_ids(0..0)).await;
        expect_rows(0);
        settle(window, cx).await;
    }
    report("mount", samples, n);

    sample(window, cx, |_, _| set_ids(0..n)).await;
    settle(window, cx).await;
    // Bring item n / 2 to the middle of the screen, so that its changes can be seen.
    let before = seen(|seen| seen.head_y);
    let down = target as f32 * ROW - 360.;
    sample(window, cx, |window, cx| {
        let event = ScrollEvent {
            position: point(px(600.), px(400.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-down))),
            ..ScrollEvent::default()
        };
        window.dispatch_event(event.to_platform_input(), cx);
    })
    .await;
    settle(window, cx).await;
    let scrolled = before - seen(|seen| seen.head_y);
    assert!(
        (scrolled - down).abs() < 1.,
        "scrolled {scrolled} px to the item"
    );

    let mut samples = Vec::new();
    for round in 0..warm + count {
        let old = seen(|seen| seen.items[target].1);
        let time = sample(window, cx, |_, _| {
            let state = TARGET.get().expect("item n / 2 is on screen");
            state.update(|n| *n += 1);
        })
        .await;
        seen(|seen| {
            assert_eq!(
                seen.items[target],
                (seen.draw, old + 1),
                "item n / 2 shows one more"
            );
            assert_eq!(seen.item_renders, n, "item renders");
        });
        if round >= warm {
            samples.push(time);
        }
    }
    report("update_one", samples, n);

    let mut samples = Vec::new();
    for round in 0..warm + count {
        let old = seen(|seen| seen.header.1);
        let time = sample(window, cx, |_, _| {
            HEADER
                .get()
                .expect("the screen is open")
                .update(|n| *n += 1);
        })
        .await;
        seen(|seen| {
            assert_eq!(
                seen.header,
                (seen.draw, old + 1),
                "the header shows one more"
            );
            assert_eq!(seen.item_renders, n, "item renders");
        });
        if round >= warm {
            samples.push(time);
        }
    }
    report("update_header", samples, n);

    let mut samples = Vec::new();
    for round in 0..warm + count {
        let old: Vec<i64> = seen(|seen| seen.items[..n].iter().map(|item| item.1).collect());
        let time = sample(window, cx, |_, _| SHARED.update(|n| *n += 1)).await;
        seen(|seen| {
            for (item, old) in seen.items[..n].iter().zip(old) {
                assert_eq!(*item, (seen.draw, old + 1), "every item shows one more");
            }
        });
        if round >= warm {
            samples.push(time);
        }
    }
    report("update_all", samples, n);
    page::log("DONE");
}

fn main() {
    gpui_platform::web_init();
    seen(|seen| seen.items = vec![(0, 0); items()]);
    app("Bench").size(1200, 800).run(screen);
}
