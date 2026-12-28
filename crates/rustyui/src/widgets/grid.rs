//! Children in rows and columns of equal size.

use super::{
    frame::Frame,
    layout::{raised, z_index},
};
use crate::{
    AnyView, Children, IntoChildren, Style, View,
    mount::placed,
    style::{StyleData, write},
};
use gpui::Styled;

/// Places children in a grid. The columns are equal, and the children fill them from the left
/// to the right, and then the next row. Without [`columns`](Grid::columns) it is one column.
/// Set the space between with `gap`, and let a child take more with `column_span` and `row_span`.
///
/// ```
/// use rustyui::prelude::*;
///
/// grid((text("Name").column_span(2), text("Age"), text("Ana"), text("Bo"), text("31")))
///     .columns(3)
///     .gap(8);
/// ```
pub fn grid(children: impl IntoChildren) -> Grid {
    let mut style = Box::<StyleData>::default();
    style.write().grid().grid_cols(1);
    Grid {
        style,
        children: children.into_children(),
    }
}

/// Made with [`grid`].
#[must_use = "a grid is only drawn when it is returned or placed inside another widget"]
pub struct Grid {
    style: Box<StyleData>,
    children: Children,
}

impl Grid {
    /// The number of columns, which are equally wide. At least 1.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// grid((text("A"), text("B"))).columns(2);
    /// ```
    pub fn columns(self, columns: u16) -> Self {
        write(self, |it| it.grid_cols(columns.max(1)))
    }

    /// The number of rows, which are equally high and share the height of the grid, so the grid
    /// needs a height. Without this the rows are as high as their children. At least 1.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// grid((text("A"), text("B"))).columns(2).rows(1).height(40);
    /// ```
    pub fn rows(self, rows: u16) -> Self {
        write(self, |it| it.grid_rows(rows.max(1)))
    }
}

impl Style for Grid {
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.style
    }
}

impl View for Grid {
    fn view(self) -> AnyView {
        let z = z_index(&self.style);
        raised(placed(Frame::new(self.style, false, self.children)), z)
    }
}
