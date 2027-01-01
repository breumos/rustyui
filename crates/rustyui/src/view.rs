//! Turning values into something on the screen: views, children and text.

use crate::{
    mount::{Key, KeyMap, Spot, Steps, wrapped, wrapped_in},
    order::{change, changes, take_index, written_at},
    widgets::{cover::in_upper_layer, text::text},
};
use gpui::{AnyElement, App, Axis, IntoElement, LayoutId, Window};
use std::{
    fmt::{Display, Write},
    hash::Hash,
};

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

/// Like [`raw`], for a widget that may be `absolute`: then it takes no room in a scroll.
pub(crate) fn raw_in(element: impl IntoElement, in_flow: bool) -> AnyView {
    wrapped_in(element.into_element(), in_flow)
}

/// The content of a widget. Take it as a prop, and pass it on to `column`, `row` or another widget.
#[derive(Default)]
pub struct Children {
    items: Vec<KeyedChild>,
    added: usize,
    /// The index and the position of each child, in the order they are drawn. Empty when none has
    /// an index, and they are drawn as written. Found when they are laid out.
    drawn: Vec<(u16, usize)>,
    /// Whether something here or in the children is not drawn in the written order.
    reordered: bool,
}

/// How many children are built, then laid out. The code that builds a child and the code that lays
/// it out do not fit in the 64 KB instruction cache of a processor together, but each does alone.
/// One by one, each child would load both again. Measured with 1000 items: 8 or 32 are no better.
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

    /// Puts each child in what `wrap` makes of its position and its element. It keeps its state when
    /// its siblings change.
    pub(crate) fn wrapped(mut self, wrap: impl Fn(usize, AnyElement) -> AnyView) -> Self {
        let children = self.items.into_iter().enumerate();
        let wrapped = children.map(|(position, KeyedChild { key, view, .. })| {
            KeyedChild::new(key, wrap(position, view.at(Spot::ONLY)))
        });
        self.items = wrapped.collect();
        self
    }

    /// Lays out the children where they are, as the items of a scroll that goes along `item` if
    /// there is one. They are built and laid out [`AT_A_TIME`] at a time.
    pub(crate) fn request_layout(&mut self, item: Option<Axis>, window: &mut Window, cx: &mut App) {
        let count = self.items.len();
        // What was laid out elsewhere is not of a child.
        take_index();
        for (part, some) in self.items.chunks_mut(AT_A_TIME).enumerate() {
            for KeyedChild { key, view, .. } in &mut *some {
                view.place(Spot { key: *key, item });
                view.build(window, cx);
            }
            for (position, child) in some.iter_mut().enumerate() {
                child.layout = Some(child.view.element().request_layout(window, cx));
                let index = take_index();
                if index > 0 {
                    if self.drawn.is_empty() {
                        self.drawn = (0..count).map(|position| (0, position)).collect();
                    }
                    self.drawn[part * AT_A_TIME + position].0 = index;
                }
            }
        }
        // Those with the same index stay as they are written.
        self.drawn.sort_unstable();
    }

    /// The layouts of the children, once they are laid out.
    pub(crate) fn layouts(&self) -> impl Iterator<Item = LayoutId> {
        self.items.iter().filter_map(|child| child.layout)
    }

    /// Prepaints the children in the order of their index. One with an index keeps the pointer from
    /// what is under it.
    pub(crate) fn prepaint(&mut self, window: &mut Window, cx: &mut App) {
        let (reordered, ()) = changes(|| {
            if self.drawn.is_empty() {
                for child in &mut self.items {
                    child.view.element().prepaint(window, cx);
                }
                return;
            }
            if !self.drawn.is_sorted_by_key(|&(_, position)| position) {
                change();
            }
            for &(index, position) in &self.drawn {
                let child = self.items[position].view.element();
                if index > 0 {
                    in_upper_layer(|| {
                        child.prepaint(window, cx);
                    });
                } else {
                    child.prepaint(window, cx);
                }
            }
        });
        self.reordered = reordered;
    }

    /// Paints the children in the order they were prepainted in. Tab finds them as written.
    pub(crate) fn paint(&mut self, window: &mut Window, cx: &mut App) {
        if !self.reordered {
            for child in &mut self.items {
                child.view.element().paint(window, cx);
            }
            return;
        }
        for place in 0..self.items.len() {
            let position = self
                .drawn
                .get(place)
                .map_or(place, |&(_, position)| position);
            let child = self.items[position].view.element();
            written_at(position, window, |window| child.paint(window, cx));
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
                let count = [$(stringify!($name)),*].len();
                let children = Children {
                    items: Vec::with_capacity(count),
                    ..Children::default()
                };
                children$(.add($name))*
            }
        }
    };
}
for_tuples!(tuple_into_children: A B C D E F G H I J K L M N O P Q R S T);

/// Tells items with equal names apart by their order.
pub(crate) struct ItemKeys {
    counts: KeyMap<Key, u64>,
}

impl ItemKeys {
    /// For about `count` items.
    pub(crate) fn of(count: usize) -> Self {
        Self {
            counts: KeyMap::with_capacity_and_hasher(count, Default::default()),
        }
    }

    /// The key of the next item, which is called `name`.
    pub(crate) fn next(&mut self, name: Key) -> Key {
        let count = self.counts.entry(name).or_default();
        *count += 1;
        name.repeated(*count)
    }
}

/// Draws every item. `key` tells items apart, so state follows an item when the order changes.
/// Items with the same key are told apart by their order.
pub fn each<T, K: Hash, V: View>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
    view: impl Fn(T) -> V,
) -> Children {
    let items = items.into_iter();
    let mut keys = ItemKeys::of(items.size_hint().0);
    let items = items
        .map(|item| KeyedChild::new(keys.next(Key::named(&key(&item))), view(item).view()))
        .collect();
    Children {
        items,
        ..Children::default()
    }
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
                let mut text = String::new();
                $(write!(text, "{}", $name).expect("a Display implementation returned an error");)*
                text
            }
        }
    };
}
for_tuples!(tuple_into_text: A B C D E F G H I J K L);
