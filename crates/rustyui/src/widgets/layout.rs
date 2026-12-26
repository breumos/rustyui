//! Widgets that place other widgets.

use crate::{AnyView, Children, IntoChildren, Read, Style, THEME, View, raw};
use gpui::{Div, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div, px};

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
                    let layer = div().child(child);
                    if index == 0 {
                        layer
                    } else {
                        layer.absolute().inset_0()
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
        frame: div().flex().flex_col().min_h_0(),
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
        // Without this the children would shrink instead of overflowing.
        let children = self
            .children
            .into_elements()
            .map(|child| div().flex_none().child(child));
        let frame = self.frame.id("scroll");
        raw(if self.horizontal {
            frame.flex_row().overflow_x_scroll().children(children)
        } else {
            frame.overflow_y_scroll().children(children)
        })
    }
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
        let line = div().flex_none().bg(THEME.get().border.hsla());
        raw(if self.vertical {
            line.w(px(1.))
        } else {
            line.h(px(1.))
        })
    }
}
