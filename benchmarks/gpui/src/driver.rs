//! Changes state, draws, checks what was rendered, and writes the numbers.

use crate::{
    common::{Kind, ROW, Setup, seen, setup, ui_font},
    raw, ruiapp,
};
use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, InputEvent, ScrollDelta, ScrollEvent, Window, font,
    point, px,
};
use std::{
    cell::Cell,
    future::Future,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll},
    time::Instant,
};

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

/// One sample in milliseconds: the whole, and its parts.
#[derive(Clone, Copy)]
struct Sample {
    total: f64,
    /// The write and, for RustyUI, the task that notifies the widgets.
    write: f64,
    build: f64,
    layout_prepaint: f64,
    paint: f64,
}

fn ms(from: Instant, to: Instant) -> f64 {
    to.duration_since(from).as_secs_f64() * 1000.
}

struct Driver {
    window: AnyWindowHandle,
    setup: Setup,
}

impl Driver {
    /// From the change of state until the frame is computed.
    async fn sample(
        &self,
        cx: &mut AsyncApp,
        change: impl FnOnce(&mut Window, &mut App),
    ) -> Sample {
        seen(|seen| {
            seen.draw += 1;
            seen.item_renders = 0;
            seen.highest_item = 0;
            seen.laid_out = None;
            seen.painting = None;
        });
        let start = Instant::now();
        cx.update_window(self.window, |_, window, cx| change(window, cx))
            .expect("the window is open");
        Yield(false).await;
        let (drawing, end) = cx
            .update_window(self.window, |_, window, cx| {
                let drawing = Instant::now();
                let arena = window.draw(cx);
                let end = Instant::now();
                arena.clear(cx);
                (drawing, end)
            })
            .expect("the window is open");
        let (laid_out, painting) = seen(|seen| {
            (
                seen.laid_out.expect("the screen was drawn"),
                seen.painting.expect("the screen was painted"),
            )
        });
        Sample {
            total: ms(start, end),
            write: ms(start, drawing),
            build: ms(drawing, laid_out),
            layout_prepaint: ms(laid_out, painting),
            paint: ms(painting, end),
        }
    }

    /// Draws until what follows from the last change, such as a scrollbar, is done.
    async fn settle(&self, cx: &mut AsyncApp) {
        for _ in 0..2 {
            self.sample(cx, |_, _| {}).await;
        }
    }

    /// The change that replaces the items on the screen.
    fn items(&self, range: std::ops::Range<usize>) -> impl FnOnce(&mut Window, &mut App) + use<> {
        let kind = self.setup.kind;
        move |_, cx| match kind {
            Kind::RustyUi => ruiapp::set_ids(range.collect()),
            _ => raw::set_ids(range, cx),
        }
    }

    async fn wheel(&self, cx: &mut AsyncApp, down: f32) -> Sample {
        self.sample(cx, move |window, cx| {
            let event = ScrollEvent {
                position: point(px(600.), px(400.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(-down))),
                ..ScrollEvent::default()
            };
            window.dispatch_event(event.to_platform_input(), cx);
        })
        .await
    }

    fn line(&self, scenario: &str, samples: &[Sample], note: &str) {
        let (median, p95) = stats(samples.iter().map(|sample| sample.total));
        println!(
            r#"{{"impl":"{}","scenario":"{scenario}","n":{},"median_ms":{median:.4},"p95_ms":{p95:.4},"samples":{},"note":"{note}"}}"#,
            self.setup.kind.name(),
            self.setup.n,
            samples.len(),
        );
    }

    fn phases(&self, samples: &[Sample]) {
        let part = |f: fn(&Sample) -> f64| stats(samples.iter().map(f)).0;
        println!(
            r#"PHASES {{"impl":"{}","scenario":"update_one","n":{},"write_ms":{:.4},"build_ms":{:.4},"layout_prepaint_ms":{:.4},"paint_ms":{:.4},"total_ms":{:.4},"samples":{},"method":"medians of the timed samples; probe elements of no size as first and last child of the screen mark the end of request_layout and the start of paint inside Window::draw; build = draw start to the end of request_layout (app render code and element building), layout_prepaint = taffy layout and prepaint, paint = paint and the end of the frame, write = state change and notify before draw"}}"#,
            self.setup.kind.name(),
            self.setup.n,
            part(|s| s.write),
            part(|s| s.build),
            part(|s| s.layout_prepaint),
            part(|s| s.paint),
            part(|s| s.total),
            samples.len(),
        );
    }
}

/// The median and the 95th percentile.
fn stats(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    let n = values.len();
    let median = (values[(n - 1) / 2] + values[n / 2]) / 2.;
    (median, values[(n * 95).div_ceil(100) - 1])
}

/// Stops with a message if the text system only pretends to measure text, and if a task that was
/// queued before a [`Yield`] has not run after it.
async fn check(cx: &mut AsyncApp) -> String {
    let note = cx.update(|cx| {
        let family = ui_font(cx);
        let text = cx.text_system();
        let id = text.resolve_font(&font(family.clone()));
        let advance = |letter| f32::from(text.advance(id, px(14.), letter).expect("a glyph").width);
        let (thin, wide) = (advance('i'), advance('W'));
        assert!(
            thin > 0. && wide > 2. * thin,
            "fake text system: i {thin}, W {wide}"
        );
        format!("font {family}, advance of i {thin:.2} px and of W {wide:.2} px")
    });
    let ran = Rc::new(Cell::new(false));
    let flag = ran.clone();
    cx.spawn(async move |_| flag.set(true)).detach();
    Yield(false).await;
    assert!(ran.get(), "queued tasks do not run in order");
    note
}

pub async fn run(window: AnyWindowHandle, cx: &mut AsyncApp) {
    let driver = Driver {
        window,
        setup: setup(),
    };
    let text = check(cx).await;
    eprintln!(
        "{} n={}: real text system, {text}",
        driver.setup.kind.name(),
        driver.setup.n
    );
    driver.settle(cx).await;
    if driver.setup.virtual_list {
        list_scroll(&driver, cx).await;
    } else {
        scroll_area(&driver, cx).await;
    }
    cx.update(|cx| cx.quit());
}

async fn list_scroll(driver: &Driver, cx: &mut AsyncApp) {
    let (mut samples, mut renders) = (Vec::new(), Vec::new());
    driver.wheel(cx, 400.).await;
    let mut highest = seen(|seen| seen.highest_item);
    for round in 0..110 {
        let sample = driver.wheel(cx, 400.).await;
        let now = seen(|seen| seen.highest_item);
        assert_eq!(now, highest + 10, "400 px are ten rows");
        highest = now;
        if round >= 10 {
            samples.push(sample);
            renders.push(seen(|seen| seen.item_renders));
        }
    }
    renders.sort_unstable();
    let note = match driver.setup.kind {
        Kind::RustyUi => "rustyui list (gpui::list, 200 px overdraw)",
        Kind::Raw => "gpui uniform_list",
        Kind::Cached => {
            "gpui uniform_list; every visible row moves, so no cached view can be reused"
        }
    };
    let note = format!(
        "{note}; {} item renders per sample",
        renders[renders.len() / 2]
    );
    driver.line("list_scroll", &samples, &note);
}

/// Checks that the content is as high as its rows.
fn expect_rows(rows: usize) {
    let height = seen(|seen| seen.tail_y - seen.head_y);
    assert_eq!(height, rows as f32 * ROW, "the height of the content");
}

async fn scroll_area(driver: &Driver, cx: &mut AsyncApp) {
    let Setup { kind, n, .. } = driver.setup;
    let (warm, count) = if n >= 5000 { (3, 30) } else { (10, 100) };
    let target = n / 2;
    let renders = |seen_renders: usize| format!("{seen_renders} item renders per sample");
    // How many items are rendered again when one of them, or none, changed.
    let (all, header_renders) = if kind == Kind::Cached { (1, 0) } else { (n, n) };

    // mount
    let (mount_warm, mount_count) = if n >= 5000 { (3, 30) } else { (3, 20) };
    let mut samples = Vec::new();
    for round in 0..mount_warm + mount_count {
        let change = driver.items(0..n);
        let sample = driver.sample(cx, change).await;
        assert_eq!(seen(|seen| seen.item_renders), n, "every item appeared");
        expect_rows(n);
        if round >= mount_warm {
            samples.push(sample);
        }
        let change = driver.items(0..0);
        driver.sample(cx, change).await;
        expect_rows(0);
        driver.settle(cx).await;
    }
    driver.line("mount", &samples, &renders(n));

    let change = driver.items(0..n);
    driver.sample(cx, change).await;
    driver.settle(cx).await;
    // Bring item n / 2 to the middle of the screen, so that its changes can be seen.
    let before = seen(|seen| seen.head_y);
    driver.wheel(cx, target as f32 * ROW - 360.).await;
    driver.settle(cx).await;
    let scrolled = before - seen(|seen| seen.head_y);
    assert!(
        (scrolled - (target as f32 * ROW - 360.)).abs() < 1.,
        "scrolled {scrolled} px to the item"
    );

    // update_one
    let mut samples = Vec::new();
    for round in 0..warm + count {
        let old = seen(|seen| seen.items[target].1);
        let sample = driver
            .sample(cx, move |_, cx| match kind {
                Kind::RustyUi => ruiapp::bump_one(),
                _ => raw::bump_one(target, cx),
            })
            .await;
        seen(|seen| {
            assert_eq!(
                seen.items[target],
                (seen.draw, old + 1),
                "item n / 2 shows one more"
            );
            assert_eq!(seen.item_renders, all, "item renders");
        });
        if round >= warm {
            samples.push(sample);
        }
    }
    driver.line("update_one", &samples, &renders(all));
    if n == 1000 && kind != Kind::Cached {
        driver.phases(&samples);
    }

    // update_header
    let mut samples = Vec::new();
    for round in 0..warm + count {
        let old = seen(|seen| seen.header.1);
        let sample = driver
            .sample(cx, move |_, cx| match kind {
                Kind::RustyUi => ruiapp::bump_header(),
                _ => raw::bump_header(cx),
            })
            .await;
        seen(|seen| {
            assert_eq!(
                seen.header,
                (seen.draw, old + 1),
                "the header shows one more"
            );
            assert_eq!(seen.item_renders, header_renders, "item renders");
        });
        if round >= warm {
            samples.push(sample);
        }
    }
    driver.line("update_header", &samples, &renders(header_renders));

    // update_all
    let mut samples = Vec::new();
    for round in 0..warm + count {
        let old: Vec<i64> = seen(|seen| seen.items[..n].iter().map(|item| item.1).collect());
        let sample = driver
            .sample(cx, move |_, cx| match kind {
                Kind::RustyUi => ruiapp::bump_all(),
                _ => raw::bump_all(cx),
            })
            .await;
        seen(|seen| {
            for (item, old) in seen.items[..n].iter().zip(old) {
                assert_eq!(*item, (seen.draw, old + 1), "every item shows one more");
            }
        });
        if round >= warm {
            samples.push(sample);
        }
    }
    driver.line("update_all", &samples, &renders(n));

    // remove_insert
    let (mut samples, mut removes, mut inserts) = (Vec::new(), Vec::new(), Vec::new());
    for round in 0..(warm + count / 2) {
        let removed = driver
            .sample(cx, move |_, cx| match kind {
                Kind::RustyUi => {
                    let mut ids = ruiapp::ids();
                    ids.remove(target);
                    ruiapp::set_ids(ids);
                }
                _ => raw::remove(target, cx),
            })
            .await;
        seen(|seen| {
            assert_eq!(seen.listed, n - 1, "one item less");
            assert_ne!(seen.items[target].0, seen.draw, "item n / 2 is gone");
        });
        expect_rows(n - 1);
        let remove_renders = seen(|seen| seen.item_renders);
        let inserted = driver
            .sample(cx, move |_, cx| match kind {
                Kind::RustyUi => {
                    let mut ids = ruiapp::ids();
                    ids.insert(target, target);
                    ruiapp::set_ids(ids);
                }
                _ => raw::insert(target, target, cx),
            })
            .await;
        seen(|seen| assert_eq!(seen.items[target].0, seen.draw, "item n / 2 is back"));
        expect_rows(n);
        if round >= warm {
            samples.extend([removed, inserted]);
            removes.push(remove_renders);
            inserts.push(seen(|seen| seen.item_renders));
        }
    }
    let note = format!(
        "removes and inserts together; {} item renders per remove and {} per insert",
        removes[0], inserts[0]
    );
    driver.line("remove_insert", &samples, &note);
}
