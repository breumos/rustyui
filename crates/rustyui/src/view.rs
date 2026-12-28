//! Turning values into something on the screen: views, children and text.

use crate::{
    mount::{Key, KeyMap, Spot, Steps, wrapped},
    widgets::text::text,
};
use gpui::{AnyElement, App, Axis, IntoElement, LayoutId, Window};
use std::fmt::{Debug, Display, Write};

/// Any view, with its type erased. [`View::view`] makes one.
pub struct AnyView(pub(crate) AnyElement, pub(crate) &'static Steps);

/// Something that can be drawn: a widget or a text.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a view",
    note = "a widget must return another widget or a text"
)]
pub trait View: Sized {
    /// Erases the type, so branches can return different widgets.
    fn view(self) -> AnyView;
}

impl View for AnyView {
    fn view(self) -> AnyView {
        self
    }
}

impl View for &str {
    fn view(self) -> AnyView {
        text(self).view()
    }
}

impl View for String {
    fn view(self) -> AnyView {
        text(self).view()
    }
}

/// Wraps a GPUI element as a view, for anything `rustyui` does not cover.
pub fn raw(element: impl IntoElement) -> AnyView {
    wrapped(element.into_element())
}

/// The content of a widget. Take it as a prop, and pass it on to `column`, `row` or another widget.
#[derive(Default)]
pub struct Children {
    items: Vec<KeyedChild>,
    added: usize,
}

/// How many children are built before they are laid out. What they hold still fits a cache then.
const AT_A_TIME: usize = 16;

/// A child and what tells it from its siblings: its position, or its key in [`each`], and the
/// positions of the groups around it.
struct KeyedChild {
    key: Key,
    view: AnyView,
    /// Set when it is laid out.
    layout: Option<LayoutId>,
}

impl KeyedChild {
    fn new(key: Key, view: AnyView) -> Self {
        let layout = None;
        Self { key, view, layout }
    }
}

impl Children {
    fn add(mut self, child: impl Child) -> Self {
        let position = self.added;
        self.added += 1;
        child.add_to(position, &mut self);
        self
    }

    /// The children as GPUI elements. Each keeps its state when its siblings change.
    pub(crate) fn into_elements(self) -> impl Iterator<Item = AnyElement> {
        let children = self.items.into_iter();
        children.map(|KeyedChild { key, view, .. }| view.at(Spot { key, item: None }))
    }

    /// Lays out the children where they are, as the items of a scroll that goes along `item` if
    /// there is one.
    ///
    /// They are built some at a time and then laid out, not one by one. The code of both together
    /// is larger than the fastest cache of a processor, and would be read again for each child.
    pub(crate) fn request_layout(&mut self, item: Option<Axis>, window: &mut Window, cx: &mut App) {
        for some in self.items.chunks_mut(AT_A_TIME) {
            for KeyedChild { key, view, .. } in &mut *some {
                view.place(Spot { key: *key, item });
                view.build(window, cx);
            }
            for child in some {
                child.layout = Some(child.view.element().request_layout(window, cx));
            }
        }
    }

    /// The layouts of the children, once they are laid out.
    pub(crate) fn layouts(&self) -> impl Iterator<Item = LayoutId> {
        self.items.iter().filter_map(|child| child.layout)
    }

    /// Runs `f` on each child as a GPUI element.
    pub(crate) fn each(&mut self, mut f: impl FnMut(&mut AnyElement)) {
        for child in &mut self.items {
            f(child.view.element());
        }
    }
}

/// One entry of a group of children.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be a child",
    note = "for a list use each(items, |item| item.id, |item| ...)"
)]
pub trait Child {
    #[doc(hidden)]
    fn add_to(self, position: usize, children: &mut Children);
}

impl<V: View> Child for V {
    fn add_to(self, position: usize, children: &mut Children) {
        let child = KeyedChild::new(Key::position(position), self.view());
        children.items.push(child);
    }
}

impl<C: Child> Child for Option<C> {
    fn add_to(self, position: usize, children: &mut Children) {
        if let Some(child) = self {
            child.add_to(position, children);
        }
    }
}

impl Child for Children {
    fn add_to(self, position: usize, children: &mut Children) {
        let group = Key::position(position);
        let items = self.items.into_iter();
        children
            .items
            .extend(items.map(|child| KeyedChild::new(group.child(child.key), child.view)));
    }
}

/// One child, or several in parentheses: `column((a, b, c))`. A group holds up to 20.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used as children",
    note = "pass one widget, or several in parentheses: column((a, b))",
    note = "for a list use each(items, |item| item.id, |item| ...)"
)]
pub trait IntoChildren {
    /// The same content as a list of children.
    fn into_children(self) -> Children;
}

impl<V: View> IntoChildren for V {
    fn into_children(self) -> Children {
        Children::default().add(self)
    }
}

impl<C: Child> IntoChildren for Option<C> {
    fn into_children(self) -> Children {
        Children::default().add(self)
    }
}

impl IntoChildren for Children {
    fn into_children(self) -> Children {
        self
    }
}

impl IntoChildren for () {
    fn into_children(self) -> Children {
        Children::default()
    }
}

/// Implements a trait for tuples of every length up to the number of names given.
macro_rules! for_tuples {
    ($implement:ident: $($name:ident)*) => { for_tuples!(@ $implement [] $($name)*); };
    (@ $implement:ident [$($done:ident)*] $next:ident $($rest:ident)*) => {
        $implement!($($done)* $next);
        for_tuples!(@ $implement [$($done)* $next] $($rest)*);
    };
    (@ $implement:ident [$($done:ident)*]) => {};
}
pub(crate) use for_tuples;

macro_rules! tuple_into_children {
    ($($name:ident)*) => {
        impl<$($name: Child),*> IntoChildren for ($($name,)*) {
            #[allow(non_snake_case)]
            fn into_children(self) -> Children {
                let ($($name,)*) = self;
                Children::default()$(.add($name))*
            }
        }
    };
}
for_tuples!(tuple_into_children: A B C D E F G H I J K L M N O P Q R S T);

/// Makes the key of each item of a list from what the app calls it. Equal ones are told apart by
/// their order.
#[derive(Default)]
pub(crate) struct ItemKeys {
    counts: KeyMap<Key, u64>,
    /// Used again for each item, so writing one allocates nothing.
    written: String,
}

impl ItemKeys {
    pub(crate) fn next(&mut self, name: &impl Debug) -> Key {
        self.written.clear();
        write!(self.written, "{name:?}").expect("a Debug implementation returned an error");
        let key = Key::named(&self.written);
        let count = self.counts.entry(key).or_default();
        *count += 1;
        key.repeated(*count)
    }
}

/// Draws every item. `key` tells items apart, so state follows an item when the order changes.
/// Items with the same key are told apart by their order.
pub fn each<T, K: Debug, V: View>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
    view: impl Fn(T) -> V,
) -> Children {
    let mut keys = ItemKeys::default();
    let items = items
        .into_iter()
        .map(|item| KeyedChild::new(keys.next(&key(&item)), view(item).view()))
        .collect();
    Children { items, added: 0 }
}

/// Draws something only while `condition` is true: a view, or several from [`each`].
pub fn when<C: Child>(condition: bool, child: impl FnOnce() -> C) -> Option<C> {
    condition.then(child)
}

/// A text: one value, or a group of up to 12 values that are joined, such as `("Count: ", count)`.
///
/// `Kind` tells the two apart. The compiler always finds it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be shown as text",
    note = "pass a text, a number, or a group such as (\"Count: \", count)"
)]
pub trait IntoText<Kind> {
    /// The joined text.
    fn into_text(self) -> String;
}

#[doc(hidden)]
pub struct OneValue;
#[doc(hidden)]
pub struct Group;

impl<T: Display> IntoText<OneValue> for T {
    fn into_text(self) -> String {
        self.to_string()
    }
}

macro_rules! tuple_into_text {
    ($($name:ident)*) => {
        impl<$($name: Display),*> IntoText<Group> for ($($name,)*) {
            #[allow(non_snake_case)]
            fn into_text(self) -> String {
                let ($($name,)*) = self;
                [$($name.to_string()),*].concat()
            }
        }
    };
}
for_tuples!(tuple_into_text: A B C D E F G H I J K L);
