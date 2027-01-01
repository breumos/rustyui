//! Mounts the items, brings the middle one on screen and times changes of its count. A list is
//! scrolled instead.

use crate::{common::seen, raw, rui, variant};
use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, InputEvent, ScrollDelta, ScrollEvent, Window,
    point, px,
};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
    time::Instant,
};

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

/// The only drawings that callgrind counts.
#[inline(never)]
fn counted_draw(window: &mut Window, cx: &mut App) -> gpui::ArenaClearNeeded {
    std::hint::black_box(window.draw(cx))
}

/// Total, build, layout and prepaint, paint: in milliseconds.
async fn sample(
    handle: AnyWindowHandle,
    cx: &mut AsyncApp,
    counted: bool,
    change: impl FnOnce(&mut Window, &mut App),
) -> [f64; 4] {
    seen(|seen| {
        seen.draw += 1;
        seen.item_renders = 0;
        seen.highest_item = 0;
    });
    let start = Instant::now();
    cx.update_window(handle, |_, window, cx| change(window, cx))
        .expect("the window is open");
    Yield(false).await;
    let (drawing, end) = cx
        .update_window(handle, |_, window, cx| {
            let drawing = Instant::now();
            let arena = if counted {
                counted_draw(window, cx)
            } else {
                window.draw(cx)
            };
            let end = Instant::now();
            arena.clear(cx);
            (drawing, end)
        })
        .expect("the window is open");
    let (laid_out, painting) = seen(|seen| (seen.laid_out.unwrap(), seen.painting.unwrap()));
    let ms = |from: Instant, to: Instant| to.duration_since(from).as_secs_f64() * 1000.;
    [
        ms(start, end),
        ms(drawing, laid_out),
        ms(laid_out, painting),
        ms(painting, end),
    ]
}

/// How far a list scrolls before a drawing. `gpui::list` goes no further than the rows it has measured,
/// which are 200 pixels ahead.
const STEP: f32 = 160.;

fn wheel(down: f32, window: &mut Window, cx: &mut App) {
    let event = ScrollEvent {
        position: point(px(600.), px(400.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-down))),
        ..ScrollEvent::default()
    };
    window.dispatch_event(event.to_platform_input(), cx);
}

pub async fn run(window: AnyWindowHandle, cx: &mut AsyncApp) {
    let (rui, list, n) = (variant().is_rui(), variant().is_list(), variant().n());
    let item_height = variant().item_height();
    let count: usize = std::env::var("SAMPLES").map_or(40, |s| s.parse().unwrap());
    for _ in 0..2 {
        sample(window, cx, false, |_, _| {}).await;
    }
    sample(window, cx, false, move |_, cx| {
        if rui {
            rui::set_ids((0..n).collect());
        } else {
            raw::set_ids(0..n, cx);
        }
    })
    .await;
    if list {
        let renders = seen(|seen| seen.item_renders);
        assert!((20..100).contains(&renders), "{renders} rows were built");
    } else {
        assert_eq!(seen(|seen| seen.item_renders), n);
        let height = seen(|seen| seen.tail_y - seen.head_y);
        assert!(
            (height - n as f32 * item_height).abs() < n as f32 * 0.05,
            "every item of a screen has the same height: {} px each, expected {item_height}",
            height / n as f32
        );
    }
    let first = if list {
        400.
    } else {
        n as f32 / 2. * item_height - 360.
    };
    sample(window, cx, false, |window, cx| wheel(first, window, cx)).await;
    for _ in 0..2 {
        sample(window, cx, false, |_, _| {}).await;
    }

    let target = n / 2;
    let mut highest = seen(|seen| seen.highest_item);
    let warm = if count < 10 { 2 } else { 10 };
    let mut samples = Vec::new();
    for round in 0..warm + count {
        let old = seen(|seen| seen.items[target].1);
        let s = sample(window, cx, round >= warm, move |window, cx| {
            if list {
                wheel(STEP, window, cx);
            } else if rui {
                rui::bump_one();
            } else {
                raw::bump_one(target, cx);
            }
        })
        .await;
        seen(|seen| {
            if list {
                // The drawings before the first did not scroll, and built no rows ahead.
                if round > 0 {
                    assert_eq!(seen.highest_item, highest + 4, "160 px are four rows");
                }
                highest = seen.highest_item;
                return;
            }
            assert_eq!(seen.items[target], (seen.draw, old + 1));
            assert_eq!(seen.item_renders, n);
        });
        if round >= warm {
            samples.push(s);
        }
    }
    let median = |i: usize| {
        let mut values: Vec<f64> = samples.iter().map(|s| s[i]).collect();
        values.sort_by(f64::total_cmp);
        (values[(values.len() - 1) / 2] + values[values.len() / 2]) / 2.
    };
    println!(
        r#"{{"variant":"{:?}","n":{n},"samples":{count},"median_ms":{:.4},"build_ms":{:.4},"layout_prepaint_ms":{:.4},"paint_ms":{:.4}}}"#,
        variant(),
        median(0),
        median(1),
        median(2),
        median(3),
    );
    cx.update(|cx| cx.quit());
}
