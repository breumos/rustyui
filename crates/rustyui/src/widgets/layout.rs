//! Widgets that place other widgets.

use super::{
    cover::{cover, layer},
    shared::{RING, ROOM, Roomy, native, thin_scrollbar, use_native},
};
use crate::{AnyView, Children, IntoChildren, Read, Style, THEME, View, raw};
use gpui::{
    DefiniteLength, Div, InteractiveElement, ParentElement, Pixels, ScrollHandle,
    StatefulInteractiveElement, Styled, div, px,
};
use gpui_base::{Scrollbar, ScrollbarAxis, ScrollbarMode};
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
    fn view(mut self) -> AnyView {
        // A background shows the whole box.
        let filled = self.frame.style().background.is_some();
        let children = self.children.into_elements();
        let element = match self.arrangement {
            Arrangement::Column | Arrangement::Row => self.frame.children(children),
            Arrangement::Stack => {
                let layers = children.enumerate().map(|(index, child)| {
                    if index == 0 {
                        div().child(child)
                    } else {
                        // Without this, a press would also reach what the child covers.
                        div().absolute().inset_0().child(layer(child))
                    }
                });
                // The inner box keeps every layer inside the padding.
                self.frame
                    .child(div().relative().size_full().children(layers))
            }
        };
        if filled {
            raw(cover(element))
        } else {
            raw(element)
        }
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
        // The area clips what it holds. It reaches out of the frame far enough to keep the focus
        // ring of a control at its edge whole, and the content stays where it was.
        let style = area.style();
        for (padding, margin) in [
            (&mut style.padding.top, &mut style.margin.top),
            (&mut style.padding.right, &mut style.margin.right),
            (&mut style.padding.bottom, &mut style.margin.bottom),
            (&mut style.padding.left, &mut style.margin.left),
        ] {
            let own = pixels(*padding);
            if own < px(RING) {
                *padding = Some(px(RING).into());
                *margin = Some((own - px(RING)).into());
            }
        }
        // Room for the scrollbar, so it does not cover the content.
        let side = if horizontal {
            &mut style.padding.bottom
        } else {
            &mut style.padding.right
        };
        if pixels(*side) < px(ROOM) {
            // What the area reaches out by is part of the room.
            let out = if horizontal {
                &mut style.margin.bottom
            } else {
                &mut style.margin.right
            };
            *out = None;
            *side = Some(px(ROOM).into());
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
            let filled = frame.style().background.is_some();
            let frame = frame
                .relative()
                .child(area)
                .child(bar.mode(ScrollbarMode::Always).styles(thin_scrollbar));
            // Scrolls a control into view when the keyboard moves to it.
            let frame = Scrollbar::bind_scroll_parent(frame, Rc::new(Roomy(handle)), axis);
            if filled {
                raw(cover(frame))
            } else {
                raw(frame)
            }
        })
    }
}

/// A length that was set in pixels, or none.
fn pixels(length: Option<DefiniteLength>) -> Pixels {
    length.map_or(px(0.), |length| length.to_pixels(px(0.).into(), px(0.)))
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
        raw(cover(if self.vertical {
            line.w(px(1.))
        } else {
            line.h(px(1.))
        }))
    }
}
