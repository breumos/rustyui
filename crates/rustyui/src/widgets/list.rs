//! Long lists.

use crate::{AnyView, View, each, scroll};
use std::fmt::Debug;

/// Draws a long list, with the same arguments as [`each`]. It needs a bounded height, so put it in
/// a column with a height or one that grows.
pub fn list<T, K, V>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K + 'static,
    view: impl Fn(T) -> V + 'static,
) -> List
where
    T: Clone + 'static,
    K: Debug,
    V: View,
{
    List(scroll(each(items, key, view)).view())
}

/// Made with [`list`].
#[must_use = "a list is only drawn when it is returned or placed inside another widget"]
pub struct List(AnyView);

impl View for List {
    fn view(self) -> AnyView {
        self.0
    }
}
