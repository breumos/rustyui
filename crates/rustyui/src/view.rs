//! Turning values into something on the screen: views, children and text.

use crate::{mount::Slot, widgets::text::text};
use gpui::{AnyElement, ElementId, IntoElement, SharedString};
use std::{
    collections::HashMap,
    fmt::{Debug, Display, Write},
    sync::Arc,
};

/// Any view, with its type erased. [`View::view`] makes one.
pub struct AnyView(pub(crate) AnyElement);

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
    AnyView(element.into_any_element())
}

/// The content of a widget. Take it as a prop, and pass it on to `column`, `row` or another widget.
#[derive(Default)]
pub struct Children {
    items: Vec<KeyedChild>,
    added: usize,
}

/// A child and what tells it from its siblings: its position, or its key in [`each`].
///
/// A position is an [`ElementId::Integer`] and a key of [`each`] an [`ElementId::NamedInteger`], so
/// they never collide. [`nested`] adds the positions of the groups around them.
struct KeyedChild {
    key: ElementId,
    element: AnyElement,
}

/// Bits for one position in a path: enough for the 20 places of the largest tuple.
const POSITION_BITS: u32 = 5;

/// Adds `position` to a path of positions that may take `room` bits, if it still fits. No step is
/// zero, so different paths stay different numbers.
fn extend(path: u64, position: usize, room: u32) -> Option<u64> {
    // Only `Children::add` counts positions, and no tuple has more than 20 places.
    debug_assert!(position + 1 < 1 << POSITION_BITS);
    let fits = path >> (room - POSITION_BITS) == 0;
    fits.then(|| (path << POSITION_BITS) | (position as u64 + 1))
}

/// The key of a child of a group, once the group stands at `position` among other children.
fn nested(position: usize, key: ElementId) -> ElementId {
    let packed = match &key {
        ElementId::Integer(path) => extend(*path, position, u64::BITS).map(ElementId::Integer),
        // The number holds the path in its upper half, and which of the equal keys in its lower.
        ElementId::NamedInteger(name, number) => extend(number >> 32, position, 32).map(|path| {
            let same = number & u64::from(u32::MAX);
            ElementId::NamedInteger(name.clone(), (path << 32) | same)
        }),
        _ => None,
    };
    // Groups too deep for a number.
    packed.unwrap_or_else(|| ElementId::NamedChild(Arc::new(key), position.to_string().into()))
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
        self.items
            .into_iter()
            .map(|child| Slot::new(child.key, child.element))
            .map(IntoElement::into_any_element)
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
        children.items.push(KeyedChild {
            key: ElementId::Integer(position as u64 + 1),
            element: self.view().0,
        });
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
        let items = self.items.into_iter();
        children.items.extend(items.map(|child| KeyedChild {
            key: nested(position, child.key),
            element: child.element,
        }));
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

/// Makes the name of each item of a list from its key. Equal keys are told apart by their order.
#[derive(Default)]
pub(crate) struct ItemNames {
    counts: HashMap<SharedString, u64>,
    /// Used again for each key, so writing one allocates nothing.
    written: String,
}

impl ItemNames {
    pub(crate) fn next(&mut self, key: &impl Debug) -> SharedString {
        let (key, same) = self.count(key);
        format!("{same}:{key}").into()
    }

    /// The key as a text, and which of the equal keys so far this one is.
    fn count(&mut self, key: &impl Debug) -> (SharedString, u64) {
        self.written.clear();
        write!(self.written, "{key:?}").expect("a Debug implementation returned an error");
        let key = SharedString::new(&self.written);
        let same = self.counts.entry(key.clone()).or_default();
        *same += 1;
        (key, *same)
    }
}

/// Draws every item. `key` tells items apart, so state follows an item when the order changes.
/// Items with the same key are told apart by their order.
pub fn each<T, K: Debug, V: View>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
    view: impl Fn(T) -> V,
) -> Children {
    let mut names = ItemNames::default();
    let items = items
        .into_iter()
        .map(|item| {
            let (name, same) = names.count(&key(&item));
            KeyedChild {
                key: ElementId::NamedInteger(name, same),
                element: view(item).view().0,
            }
        })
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
