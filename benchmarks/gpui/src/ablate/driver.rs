//! Mounts the items, brings item N / 2 on screen and times changes of its count.

use crate::{N, common::seen, raw, rui, variant};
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

pub async fn run(window: AnyWindowHandle, cx: &mut AsyncApp) {
    let rui = variant().is_rui();
    let item_height = variant().item_height();
    let count: usize = std::env::var("SAMPLES").map_or(40, |s| s.parse().unwrap());
    for _ in 0..2 {
        sample(window, cx, false, |_, _| {}).await;
    }
    sample(window, cx, false, move |_, cx| {
        if rui {
            rui::set_ids((0..N).collect());
        } else {
            raw::set_ids(0..N, cx);
        }
    })
    .await;
    assert_eq!(seen(|seen| seen.item_renders), N);
    let height = seen(|seen| seen.tail_y - seen.head_y);
    assert!(
        (height - N as f32 * item_height).abs() < N as f32 * 0.05,
        "every item of a screen has the same height: {} px each, expected {item_height}",
        height / N as f32
    );
    sample(window, cx, false, |window, cx| {
        let event = ScrollEvent {
            position: point(px(600.), px(400.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-(N as f32 / 2. * item_height - 360.)))),
            ..ScrollEvent::default()
        };
        window.dispatch_event(event.to_platform_input(), cx);
    })
    .await;
    for _ in 0..2 {
        sample(window, cx, false, |_, _| {}).await;
    }

    let target = N / 2;
    let warm = if count < 10 { 2 } else { 10 };
    let mut samples = Vec::new();
    for round in 0..warm + count {
        let old = seen(|seen| seen.items[target].1);
        let s = sample(window, cx, round >= warm, move |_, cx| {
            if rui {
                rui::bump_one();
            } else {
                raw::bump_one(target, cx);
            }
        })
        .await;
        seen(|seen| {
            assert_eq!(seen.items[target], (seen.draw, old + 1));
            assert_eq!(seen.item_renders, N);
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
        r#"{{"variant":"{:?}","n":{N},"samples":{count},"median_ms":{:.4},"build_ms":{:.4},"layout_prepaint_ms":{:.4},"paint_ms":{:.4}}}"#,
        variant(),
        median(0),
        median(1),
        median(2),
        median(3),
    );
    cx.update(|cx| cx.quit());
}
