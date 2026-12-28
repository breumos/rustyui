//! The thin scrollbar and what keeps wheel and keys inside a scrolling area.

use super::shared::{RING, ROOM};
use gpui::{Bounds, InteractiveElement, Pixels, Point, Size, point, px};
use gpui_base::{Scrollbar, ScrollbarAxis, ScrollbarHandle, ScrollbarMode, ScrollbarStyles};
use std::rc::Rc;

/// A thin, rounded thumb close to the edge, a little wider under the pointer.
pub(super) fn thin_scrollbar(styles: ScrollbarStyles) -> ScrollbarStyles {
    styles
        .track(|track| track.width(px(ROOM)))
        .thumb(|thumb| thumb.width(px(4.)).inset(px(2.)).radius(px(2.)))
        .thumb_hover(|thumb| thumb.width(px(6.)).inset(px(1.)).radius(px(3.)))
        .thumb_active(|thumb| thumb.width(px(6.)).inset(px(1.)).radius(px(3.)))
}

/// The thin scrollbar over one axis of what `handle` scrolls.
pub(super) fn scroll_bar(
    axis: ScrollbarAxis,
    handle: &(impl ScrollbarHandle + Clone),
) -> Scrollbar {
    Scrollbar::new(handle)
        .axis(axis)
        .mode(ScrollbarMode::Always)
        .styles(thin_scrollbar)
}

/// Stops the wheel from also moving what is around `area` once it has moved `area`, which `moved`
/// tells. At its end the wheel goes on to what is around.
pub(super) fn keep_wheel<E: InteractiveElement>(area: E, moved: impl Fn() -> bool + 'static) -> E {
    area.on_scroll(move |_, _, cx| {
        if moved() {
            cx.stop_propagation();
        }
    })
}

/// Keeps the keys that scroll inside `area`: what is around it does not get those that nothing in
/// `area` used. For what covers the page, and for a field, where they belong to the text.
pub(super) fn keep_scroll_keys<E: InteractiveElement>(area: E) -> E {
    const KEYS: [&str; 8] = [
        "up", "down", "left", "right", "pageup", "pagedown", "home", "end",
    ];
    area.on_key_down(|event, _, cx| {
        if KEYS.contains(&event.keystroke.key.as_str()) {
            cx.stop_propagation();
        }
    })
}

/// Scrolls `element` to a control in it when the keyboard moves there.
pub(super) fn keep_in_view<E: InteractiveElement>(
    element: E,
    handle: impl ScrollbarHandle,
    axis: ScrollbarAxis,
) -> E {
    Scrollbar::bind_scroll_parent(element, Rc::new(Roomy(handle)), axis)
}

/// A scroll position that goes a little further when it brings a control into view, so that the
/// focus ring of the control comes into view too.
struct Roomy<H>(H);

impl<H: ScrollbarHandle> ScrollbarHandle for Roomy<H> {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.0.offset()
    }

    fn set_offset(&self, mut offset: Point<Pixels>) {
        let (now, content) = (self.0.offset(), self.0.content_size());
        let view = self.0.viewport_bounds().size;
        let max = point(
            (content.width - view.width).max(px(0.)),
            (content.height - view.height).max(px(0.)),
        );
        let further = |to: Pixels, from: Pixels, max: Pixels| {
            if to == from {
                return to;
            }
            let room = if to < from { -RING } else { RING };
            (to + px(room)).clamp(-max, px(0.))
        };
        offset.x = further(offset.x, now.x, max.x);
        offset.y = further(offset.y, now.y, max.y);
        self.0.set_offset(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        self.0.content_size()
    }
}
