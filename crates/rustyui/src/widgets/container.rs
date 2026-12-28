//! A box that builds what is in it by the room it gets.

use super::{frame::Frame, layout::remembered, shared::native};
use crate::{
    AnyView, IntoChildren, Style, View,
    mount::{Spot, mount_fn, placed},
    raw,
    style::StyleData,
};
use gpui::{ParentElement, Styled, container_query, div, relative};
use std::rc::Rc;

/// The room of a [`container`], in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Size {
    /// From the left edge to the right.
    pub width: f32,
    /// From the top edge to the bottom.
    pub height: f32,
}

/// A box that builds its content by the room it gets, so a screen can show another layout when it
/// is narrow. It fills its parent, and what is in it cannot make it larger or smaller; set a
/// `width` or `height` to size it otherwise. In a `scroll`, a `list` row or a column that is as
/// high as its content, the parent has no height to fill: set a `height`, or it has none.
/// State inside it is kept while the room changes.
///
/// ```
/// use rustyui::prelude::*;
///
/// container(|size| {
///     if size.width < 480. {
///         column((text("A"), text("B"))).view()
///     } else {
///         row((text("A"), text("B"))).view()
///     }
/// });
/// ```
pub fn container<V: View>(build: impl Fn(Size) -> V + 'static) -> Container {
    Container {
        style: Box::default(),
        build: Rc::new(move |size| build(size).view()),
    }
}

/// Made with [`container`].
#[must_use = "a container is only drawn when it is returned or placed inside another widget"]
pub struct Container {
    style: Box<StyleData>,
    build: Rc<dyn Fn(Size) -> AnyView>,
}

impl Style for Container {
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.style
    }
}

impl View for Container {
    fn view(mut self) -> AnyView {
        // It fills what is around it, unless the style says another size.
        let base = &mut self.style.base;
        base.size.width.get_or_insert(relative(1.).into());
        base.size.height.get_or_insert(relative(1.).into());
        let build = self.build;
        // What is in it stands in the room inside its padding and border, and is built when that is
        // known, so it cannot make the box larger.
        let content = native(move |_, _| {
            let build = build.clone();
            raw(remembered(container_query(move |room, _, _| {
                let size = Size {
                    width: f32::from(room.width),
                    height: f32::from(room.height),
                };
                // As wide and high as the room, and a column, so that a scroll in it ends at the
                // edge.
                div()
                    .flex()
                    .flex_col()
                    .w(room.width)
                    .h(room.height)
                    .child(mount_fn(move |_, _| build(size)).at(Spot::ONLY))
            })))
        });
        placed(Frame::new(self.style, false, content.into_children()))
    }
}
