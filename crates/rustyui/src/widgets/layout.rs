//! Widgets that place other widgets.

use super::shared::{native, use_native};
use crate::{AnyView, Children, IntoChildren, Read, Style, THEME, View, raw};
use gpui::{
    DefiniteLength, Div, InteractiveElement, ParentElement, ScrollHandle,
    StatefulInteractiveElement, Styled, div, px,
};
use gpui_base::{Scrollbar, ScrollbarAxis, ScrollbarMode, ScrollbarStyles};
use std::rc::Rc;

/// Places children below each other.
pub fn column(children: impl IntoChildren) -> Layout {
    Layout::new(Arrangement::Column, children)
}

/// Places children side by side.
pub fn row(children: impl IntoChildren) -> Layout {
    Layout::new(Arrangement::Row, children)
}

/// Places children on top of each other. The last one is on top, and the first one sets the size.
pub fn stack(children: impl IntoChildren) -> Layout {
    Layout::new(Arrangement::Stack, children)
}

enum Arrangement {
    Column,
    Row,
    Stack,
}

/// A [`column`], [`row`] or [`stack`].
#[must_use = "a layout is only drawn when it is returned or placed inside another widget"]
pub struct Layout {
    arrangement: Arrangement,
    frame: Div,
    children: Children,
}

impl Layout {
    fn new(arrangement: Arrangement, children: impl IntoChildren) -> Self {
        let frame = match arrangement {
            Arrangement::Column => div().flex().flex_col(),
            Arrangement::Row => div().flex().flex_row(),
            Arrangement::Stack => div(),
        };
        Self {
            arrangement,
            frame,
            children: children.into_children(),
        }
    }
}

impl Style for Layout {
    fn map_frame(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.frame = f(self.frame);
        self
    }
}

impl View for Layout {
    fn view(self) -> AnyView {
        let children = self.children.into_elements();
        raw(match self.arrangement {
            Arrangement::Column | Arrangement::Row => self.frame.children(children),
            Arrangement::Stack => {
                let layers = children.enumerate().map(|(index, child)| {
                    if index == 0 {
                        div().child(child)
                    } else {
                        // Without this, a press would also reach what the child covers.
                        let cover = div().block_mouse_except_scroll().child(child);
                        div().absolute().inset_0().child(cover)
                    }
                });
                // The inner box keeps every layer inside the padding.
                self.frame
                    .child(div().relative().size_full().children(layers))
            }
        })
    }
}

/// Scrolls its children when they do not fit. Give it a height, or `.grow()` in a bounded parent.
pub fn scroll(children: impl IntoChildren) -> Scroll {
    Scroll {
        frame: div().flex().flex_col().min_w_0().min_h_0(),
        children: children.into_children(),
        horizontal: false,
    }
}

/// Made with [`scroll`].
#[must_use = "a layout is only drawn when it is returned or placed inside another widget"]
pub struct Scroll {
    frame: Div,
    children: Children,
    horizontal: bool,
}

impl Scroll {
    /// Scrolls sideways, with the children side by side.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }
}

impl Style for Scroll {
    fn map_frame(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.frame = f(self.frame);
        self
    }
}

impl View for Scroll {
    fn view(self) -> AnyView {
        let Self {
            mut frame,
            children,
            horizontal,
        } = self;
        // Without the wrapper the children would shrink instead of overflowing. It stretches its
        // child across, as the scroll itself would.
        let items = children.into_elements().map(move |child| {
            let item = div().flex().flex_none();
            let item = if horizontal { item } else { item.flex_col() };
            item.child(child)
        });

        // The space around and between the children scrolls with them.
        let mut area = div().id("area").flex().flex_auto().min_w_0().min_h_0();
        let style = frame.style();
        area.style().padding = std::mem::take(&mut style.padding);
        area.style().gap = std::mem::take(&mut style.gap);
        area.style().align_items = style.align_items.take();
        // Room for the scrollbar, so it does not cover the content.
        let padding = &mut area.style().padding;
        let side = if horizontal {
            &mut padding.bottom
        } else {
            &mut padding.right
        };
        let room = DefiniteLength::from(px(SCROLLBAR_ROOM));
        if side.is_none_or(|own| own.to_pixels(px(0.).into(), px(0.)) < px(SCROLLBAR_ROOM)) {
            *side = Some(room);
        }

        native(move |_, _| {
            // Kept here, so the position survives when the content is drawn again.
            let handle = use_native(ScrollHandle::new);
            let area = area.track_scroll(&handle).children(items);
            let (area, bar, axis) = if horizontal {
                (
                    area.flex_row().overflow_x_scroll(),
                    Scrollbar::horizontal(&handle),
                    ScrollbarAxis::Horizontal,
                )
            } else {
                (
                    area.flex_col().overflow_y_scroll(),
                    Scrollbar::vertical(&handle),
                    ScrollbarAxis::Vertical,
                )
            };
            let frame = frame
                .relative()
                .child(area)
                .child(bar.mode(ScrollbarMode::Always).styles(thin));
            // Scrolls a control into view when the keyboard moves to it.
            raw(Scrollbar::bind_scroll_parent(frame, Rc::new(handle), axis))
        })
    }
}

/// How far the scrollbar reaches into the content.
const SCROLLBAR_ROOM: f32 = 8.;

/// A thin, rounded thumb close to the edge, a little wider under the pointer.
fn thin(styles: ScrollbarStyles) -> ScrollbarStyles {
    styles
        .track(|track| track.width(px(SCROLLBAR_ROOM)))
        .thumb(|thumb| thumb.width(px(4.)).inset(px(2.)).radius(px(2.)))
        .thumb_hover(|thumb| thumb.width(px(6.)).inset(px(1.)).radius(px(3.)))
        .thumb_active(|thumb| thumb.width(px(6.)).inset(px(1.)).radius(px(3.)))
}

/// Takes the free space, and so pushes its siblings apart.
pub fn spacer() -> AnyView {
    raw(div().flex_1())
}

/// A line between things.
pub fn divider() -> Divider {
    Divider { vertical: false }
}

/// Made with [`divider`].
#[must_use = "a divider is only drawn when it is returned or placed inside another widget"]
pub struct Divider {
    vertical: bool,
}

impl Divider {
    /// A line from top to bottom, for use in a row.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
}

impl View for Divider {
    fn view(self) -> AnyView {
        // `self_stretch` also fills the line in a layout that centers its children.
        let line = div()
            .flex_none()
            .self_stretch()
            .bg(THEME.get().border.hsla());
        raw(if self.vertical {
            line.w(px(1.))
        } else {
            line.h(px(1.))
        })
    }
}
