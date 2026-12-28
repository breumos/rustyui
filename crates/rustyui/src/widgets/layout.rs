//! Widgets that place other widgets.

use super::{
    cover::{cover, layer},
    frame::Frame,
};
use crate::{
    Align, AnyView, Children, IntoChildren, Justify, Read, Style, THEME, View,
    mount::placed,
    raw,
    style::{StyleData, write},
};
use gpui::{ParentElement, Styled, div, px};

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

/// A [`column()`], [`row`] or [`stack`].
#[must_use = "a layout is only drawn when it is returned or placed inside another widget"]
pub struct Layout {
    arrangement: Arrangement,
    style: Box<StyleData>,
    children: Children,
}

impl Layout {
    fn new(arrangement: Arrangement, children: impl IntoChildren) -> Self {
        let mut style = Box::<StyleData>::default();
        let it = style.write();
        match arrangement {
            Arrangement::Column => it.flex().flex_col(),
            Arrangement::Row => it.flex().flex_row(),
            Arrangement::Stack => it,
        };
        Self {
            arrangement,
            style,
            children: children.into_children(),
        }
    }
}

impl Layout {
    /// Where the children stand across the layout: left to right in a column, top to bottom in a
    /// row. Without this they are stretched. It does nothing on a [`stack`].
    pub fn align(self, align: Align) -> Self {
        write(self, |it| match align {
            Align::Start => it.items_start(),
            Align::Center => it.items_center(),
            Align::End => it.items_end(),
            Align::Stretch => it.items_stretch(),
            Align::Baseline => it.items_baseline(),
        })
    }

    /// Where the children stand along the layout: top to bottom in a column, left to right in a
    /// row. It shows only where the layout is larger than its children. It does nothing on a
    /// [`stack`].
    pub fn justify(self, justify: Justify) -> Self {
        write(self, |it| match justify {
            Justify::Start => it.justify_start(),
            Justify::Center => it.justify_center(),
            Justify::End => it.justify_end(),
            Justify::Between => it.justify_between(),
            Justify::Around => it.justify_around(),
            Justify::Evenly => it.justify_evenly(),
        })
    }

    /// Starts a new line, or a new column, with the children that do not fit. It does nothing on a
    /// [`stack`].
    pub fn wrap(self) -> Self {
        write(self, |it| it.flex_wrap())
    }
}

impl Style for Layout {
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.style
    }
}

impl View for Layout {
    fn view(self) -> AnyView {
        let (row, children) = match self.arrangement {
            Arrangement::Column => (false, self.children),
            Arrangement::Row => (true, self.children),
            Arrangement::Stack => {
                let layers = self.children.wrapped(|position, child| {
                    raw(if position == 0 {
                        div().child(child)
                    } else {
                        // Without this, a press would also reach what the child covers.
                        div().absolute().inset_0().child(layer(child))
                    })
                });
                // The inner box keeps every layer inside the padding.
                let mut inside = Box::<StyleData>::default();
                inside.write().relative().size_full();
                let layers = placed(Frame::new(inside, false, layers));
                (false, layers.into_children())
            }
        };
        placed(Frame::new(self.style, row, children))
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
