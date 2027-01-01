//! Placing widgets into GPUI, and what tells them apart.
//!
//! GPUI finds the state of an element by the ids of everything around it, and copies all those ids
//! for each element that has one. Widgets are found here instead, by a [`Key`] that is a number.

use crate::{
    AnyView,
    runtime::{self, Memory, Place, Scope},
};
use gpui::{
    A11ySubtreeBuilder, AnyElement, App, AppContext, Axis, Bounds, Element, ElementId, Empty,
    Entity, EntityId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, ParentElement,
    Pixels, Role, Styled, Window, accesskit, div,
};
use std::{
    any::TypeId,
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    hash::{BuildHasherDefault, Hash, Hasher},
    rc::Rc,
};

/// The props of a widget, and how to build it from them. `#[widget]` implements this.
#[doc(hidden)]
pub trait Widget: Sized + 'static {
    fn build(self, window: &mut Window, cx: &mut App) -> AnyView;
}

/// Places a widget on the screen. It gets its own state and is drawn again on its own.
#[doc(hidden)]
pub fn mount<W: Widget>(widget: W) -> AnyView {
    let widget = MountedWidget {
        widget: Some(widget),
        spot: None,
        built: None,
    };
    AnyView(
        widget.into_any(),
        &Steps {
            place: set_spot::<MountedWidget<W>>,
            build: Some(|element, window, cx| {
                inner::<MountedWidget<W>>(element).build(window, cx);
            }),
        },
    )
}

/// Like [`mount`], for a closure, which also gets GPUI's window and context.
///
/// Built-in widgets use it to reach GPUI. It is also for content that is built later than its
/// parent, such as the rows of a virtual list: without it, reads in there would not be tracked.
pub(crate) fn mount_fn(build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static) -> AnyView {
    struct FromFn<F>(F);
    impl<F: FnOnce(&mut Window, &mut App) -> AnyView + 'static> Widget for FromFn<F> {
        fn build(self, window: &mut Window, cx: &mut App) -> AnyView {
            (self.0)(window, cx)
        }
    }
    mount(FromFn(build))
}

/// What tells a child from its siblings, or a place on the screen from all others.
///
/// It is a hash of 128 bits, as [`TypeId`] is, so two different ones are never equal in practice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Key(u64, u64);

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.0 ^ self.1);
    }
}

impl Key {
    /// Of what is alone where it stands, such as what a widget returns.
    const ONLY: Self = Self(0, 0);

    /// The key of the child at `position` of a group.
    pub(crate) const fn position(position: usize) -> Self {
        Self(1, 1).mixed(position as u64)
    }

    /// The key of the item of a list that the app calls `name`.
    pub(crate) fn named(name: &impl Hash) -> Self {
        let mut hasher = NameHasher(Self(2, 2));
        name.hash(&mut hasher);
        hasher.0
    }

    /// Of several equal keys, the one that is the `count`th.
    pub(crate) const fn repeated(self, count: u64) -> Self {
        self.mixed(count)
    }

    /// The place of the child with `key` in this place.
    pub(crate) fn child(self, key: Self) -> Self {
        if key == Self::ONLY {
            return self;
        }
        Self(mix(self.0, key.0, ODD.0), mix(self.1, key.1, ODD.1))
    }

    const fn mixed(self, word: u64) -> Self {
        Self(mix(self.0, word, ODD.0), mix(self.1, word, ODD.1))
    }

    /// The key of what has this GPUI id.
    fn hashed(id: &impl Hash) -> Self {
        let mut hasher = KeyHasher::default();
        id.hash(&mut hasher);
        Self(4, 4).mixed(hasher.finish())
    }

    /// Where a widget starts to place what it returns.
    fn widget(entity: EntityId) -> Self {
        Self(3, 3).mixed(entity.as_u64())
    }

    /// For GPUI elements inside, which find their state by the ids around them.
    pub(crate) fn id(self) -> ElementId {
        let mut bytes = [0; 20];
        bytes[..8].copy_from_slice(&self.0.to_le_bytes());
        bytes[8..16].copy_from_slice(&self.1.to_le_bytes());
        ElementId::OpaqueId(bytes)
    }
}

/// Digits of the golden ratio and of pi.
const ODD: (u64, u64) = (0x9e37_79b9_7f4a_7c15, 0x243f_6a88_85a3_08d3);

/// Folds the two halves of a long product, so that every bit of the result depends on all of `word`.
const fn mix(state: u64, word: u64, odd: u64) -> u64 {
    let product = (state.rotate_left(26) ^ word) as u128 * odd as u128;
    // Added, so that zeros do not stay zero.
    (product as u64 ^ (product >> 64) as u64).wrapping_add(odd)
}

/// A short hasher, for a [`Key`], which is a hash already.
#[derive(Default)]
pub(crate) struct KeyHasher(u64);

impl Hasher for KeyHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = mix(self.0, word, ODD.0);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// Makes a [`Key`] of the whole name of an item, 8 bytes at a time. Two items with the same key would
/// share their state, so all 128 bits count, and not only the 64 of [`finish`](Hasher::finish).
struct NameHasher(Key);

impl Hasher for NameHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        let mut last = [0; 8];
        last[..rest.len()].copy_from_slice(rest);
        // The length tells zeros at the end from the zeros that fill up the last word.
        self.write_u64(bytes.len() as u64);
        for &word in words.iter().chain([&last]) {
            self.write_u64(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, number: u8) {
        self.write_u64(u64::from(number));
    }

    fn write_u16(&mut self, number: u16) {
        self.write_u64(u64::from(number));
    }

    fn write_u32(&mut self, number: u32) {
        self.write_u64(u64::from(number));
    }

    fn write_u64(&mut self, number: u64) {
        self.0 = self.0.mixed(number);
    }

    fn write_u128(&mut self, number: u128) {
        self.write_u64(number as u64);
        self.write_u64((number >> 64) as u64);
    }

    // The signed numbers are written as the unsigned ones of their size.
    fn write_usize(&mut self, number: usize) {
        self.write_u64(number as u64);
    }

    fn finish(&self) -> u64 {
        self.0.0
    }
}

pub(crate) type KeyMap<K, V> = HashMap<K, V, BuildHasherDefault<KeyHasher>>;

/// Where a view stands.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub(crate) key: Key,
    /// Which way the items of the scroll go that this is an item of. An item keeps its size.
    pub(crate) item: Option<Axis>,
}

impl Spot {
    /// Of what is alone where it stands.
    pub(crate) const ONLY: Self = Self {
        key: Key::ONLY,
        item: None,
    };
}

/// An element that is told where it stands before it is laid out, and so needs no box around it.
pub(crate) trait Placed: Element {
    fn place(&mut self, spot: Spot);
}

/// What is done with the element of a view before it is laid out.
pub(crate) struct Steps {
    /// Tells it where it stands.
    pub(crate) place: fn(&mut AnyElement, Spot),
    /// Builds a widget, where it is laid out later. One that was not built is built then.
    build: Option<fn(&mut AnyElement, &mut Window, &mut App)>,
}

/// The view of an element that keeps its size by itself when it is the item of a scroll.
pub(crate) fn placed<E: Placed>(element: E) -> AnyView {
    AnyView(
        element.into_any(),
        &Steps {
            place: set_spot::<E>,
            build: None,
        },
    )
}

/// The view of any GPUI element.
pub(crate) fn wrapped<E: Element>(element: E) -> AnyView {
    wrapped_in(element, true)
}

/// The view of any GPUI element. One that is `in_flow` keeps its size as the item of a scroll,
/// one that is not (it is `absolute`) takes no room there.
pub(crate) fn wrapped_in<E: Element>(element: E, in_flow: bool) -> AnyView {
    let element = Wrapped {
        element,
        spot: None,
        there: OnceCell::new(),
    };
    if in_flow {
        AnyView(
            element.into_any(),
            &Steps {
                place: |element, spot| {
                    set_spot::<Wrapped<E>>(element, spot);
                    if let Some(axis) = spot.item {
                        as_item(element, axis);
                    }
                },
                build: None,
            },
        )
    } else {
        AnyView(
            element.into_any(),
            &Steps {
                place: set_spot::<Wrapped<E>>,
                build: None,
            },
        )
    }
}

/// Puts a box around the item of a scroll.
fn as_item(element: &mut AnyElement, axis: Axis) {
    let inner = std::mem::replace(element, Empty.into_any());
    // The default align-items is stretch, so the child fills the item across the scroll axis.
    let item = div().flex().flex_none().child(inner);
    *element = match axis {
        Axis::Horizontal => item,
        Axis::Vertical => item.flex_col(),
    }
    .into_any_element();
}

fn set_spot<E: Placed>(element: &mut AnyElement, spot: Spot) {
    inner::<E>(element).place(spot);
}

fn inner<E: Element>(element: &mut AnyElement) -> &mut E {
    element.downcast_mut().expect("an element keeps its type")
}

impl AnyView {
    /// Tells the element of this view that it stands at `spot`.
    pub(crate) fn place(&mut self, spot: Spot) {
        (self.1.place)(&mut self.0, spot);
    }

    /// Builds the widget in this view, if it is one, after it was told where it stands.
    pub(crate) fn build(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(build) = self.1.build {
            build(&mut self.0, window, cx);
        }
    }

    /// The element of this view, where it is.
    pub(crate) fn element(&mut self) -> &mut AnyElement {
        &mut self.0
    }

    /// The element of this view, at `spot`.
    pub(crate) fn at(mut self, spot: Spot) -> AnyElement {
        self.place(spot);
        self.0
    }
}

/// The GPUI entity behind one widget on the screen. The widget is drawn again when it is notified.
struct Host {
    memory: Rc<RefCell<Memory>>,
    scope: Rc<Scope>,
}

impl Host {
    fn new() -> Self {
        let memory = Memory::new();
        Self {
            scope: memory.scope(),
            memory: Rc::new(RefCell::new(memory)),
        }
    }
}

/// A widget whose place only GPUI knows, and the widgets in it, by their place and type.
///
/// GPUI drops the state of an element that was not laid out in a drawing. This does the same.
#[derive(Default)]
struct Hosts {
    kept: RefCell<KeyMap<(Key, TypeId), Kept>>,
    drawing: Cell<u64>,
}

struct Kept {
    host: Entity<Host>,
    /// The last drawing that it was laid out in.
    seen: u64,
}

impl Hosts {
    /// Finds or makes the host of the widget of type `W` at `place`, and gives `f` what it holds.
    fn with<W: 'static, R>(
        &self,
        place: Key,
        cx: &mut App,
        f: impl FnOnce(EntityId, &Host) -> R,
    ) -> R {
        let key = (place, TypeId::of::<W>());
        let seen = self.drawing.get();
        let mut kept = self.kept.borrow_mut();
        let kept = kept.entry(key).or_insert_with(|| Kept {
            host: cx.new(|_| Host::new()),
            seen,
        });
        kept.seen = seen;
        // Reading it is what makes GPUI draw again when it is notified.
        f(kept.host.entity_id(), kept.host.read(cx))
    }

    /// Lets go of the widgets that were not laid out in the drawing that ends.
    fn end_drawing(&self) {
        let now = self.drawing.get();
        let mut kept = self.kept.borrow_mut();
        // Two widgets without a place of their own can share this, and then it already ended.
        if !kept.values().any(|kept| kept.seen == now) {
            return;
        }
        kept.retain(|_, kept| kept.seen == now);
        self.drawing.set(now + 1);
    }
}

/// Where the view that is being laid out stands.
struct Around {
    /// `None` outside every widget.
    hosts: Option<Rc<Hosts>>,
    place: Key,
}

thread_local! {
    static AROUND: RefCell<Around> = const {
        RefCell::new(Around { hosts: None, place: Key::ONLY })
    };
}

/// Restores what was around a widget when it is dropped, also after a panic.
struct Entered(Around);

impl Entered {
    fn new(hosts: Rc<Hosts>, place: Key) -> Self {
        let hosts = Some(hosts);
        Self(AROUND.replace(Around { hosts, place }))
    }
}

impl Drop for Entered {
    fn drop(&mut self) {
        AROUND.with_borrow_mut(|around| std::mem::swap(around, &mut self.0));
    }
}

/// Lays out what stands at `spot`, so that the views in it are found by their place there.
pub(crate) fn lay_out_at<R>(
    spot: Option<Spot>,
    window: &mut Window,
    lay_out: impl FnOnce(&mut Window) -> R,
) -> R {
    let key = match spot {
        Some(spot) => spot.key,
        // Inside an element that does not say where. Its ids tell what is in it apart.
        None => window.with_global_id(ElementId::Integer(0), |id, _| Key::hashed(id)),
    };
    let outside = AROUND.with_borrow_mut(|around| {
        let inside = around.place.child(key);
        std::mem::replace(&mut around.place, inside)
    });
    let result = lay_out(window);
    AROUND.with_borrow_mut(|around| around.place = outside);
    result
}

/// The id of what is at `spot` and is called `name` there, such as the id it would have in GPUI.
pub(crate) fn id_at(spot: Spot, name: &impl Hash) -> ElementId {
    let place = AROUND.with_borrow(|around| around.place.child(spot.key));
    place.child(Key::hashed(name)).id()
}

/// Finds or makes the [`Host`] for its place on the screen, and draws the widget there.
///
/// It is not a GPUI view: those are for drawing a part of the screen again, and a drawing builds
/// every widget.
struct MountedWidget<W> {
    widget: Option<W>,
    spot: Option<Spot>,
    built: Option<Built>,
}

/// A widget that was built.
struct Built {
    element: AnyElement,
    id: EntityId,
    scope: Rc<Scope>,
    hosts: Rc<Hosts>,
    /// Whether `hosts` is of this widget.
    owner: bool,
}

/// The hosts around a widget at `spot`, or its own if it does not stand directly in another view
/// of this crate. They are then a state of GPUI, which finds it by all the ids around.
fn hosts_at(spot: Option<Spot>, window: &mut Window) -> (Rc<Hosts>, Key, bool) {
    let id = match spot {
        Some(spot) => {
            let (hosts, place) =
                AROUND.with_borrow(|around| (around.hosts.clone(), around.place.child(spot.key)));
            if let Some(hosts) = hosts {
                return (hosts, place, false);
            }
            place.id()
        }
        None => ElementId::Integer(0),
    };
    let hosts = window.with_global_id(id, |id, window| {
        window.with_element_state(id, |hosts: Option<Rc<Hosts>>, _| {
            let hosts = hosts.unwrap_or_default();
            (hosts.clone(), hosts)
        })
    });
    (hosts, Key::ONLY, true)
}

/// Where the views in a widget stand and whose code runs, until the result is dropped.
fn enter(hosts: &Rc<Hosts>, id: EntityId, scope: &Rc<Scope>) -> impl Sized + use<> {
    let around = Entered::new(hosts.clone(), Key::widget(id));
    (runtime::enter(scope), around)
}

impl<W: Widget> MountedWidget<W> {
    fn build(&mut self, window: &mut Window, cx: &mut App) {
        let widget = self.widget.take().expect("a widget is built once");
        crate::widgets::text::reader_is_on(window.is_a11y_active());
        let (hosts, place, owner) = hosts_at(self.spot, window);
        let (id, memory, scope) = hosts.with::<W, _>(place, cx, |id, host| {
            (id, host.memory.clone(), host.scope.clone())
        });
        let _inside = enter(&hosts, id, &scope);
        // The id is for states of GPUI that the widget itself uses.
        let view = window.with_id(ElementId::View(id), |window| {
            runtime::build_widget(&memory, id, || widget.build(window, cx))
        });
        let element = view.at(Spot {
            item: self.spot.and_then(|spot| spot.item),
            ..Spot::ONLY
        });
        self.built = Some(Built {
            element,
            id,
            scope,
            hosts,
            owner,
        });
    }

    fn built(&mut self) -> &mut Built {
        self.built
            .as_mut()
            .expect("a widget is built before it is drawn")
    }
}

impl<W: Widget> Placed for MountedWidget<W> {
    fn place(&mut self, spot: Spot) {
        self.spot = Some(spot);
    }
}

impl<W: Widget> Element for MountedWidget<W> {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<Place> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        if self.built.is_none() {
            self.build(window, cx);
        }
        let built = self.built();
        let _inside = enter(&built.hosts, built.id, &built.scope);
        (built.element.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let built = self.built();
        // The rows of a list are built in here.
        let _inside = enter(&built.hosts, built.id, &built.scope);
        built.element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let built = self.built();
        built.element.paint(window, cx);
        if built.owner {
            built.hosts.end_drawing();
        }
    }
}

/// Any GPUI element. Its place on the screen is part of its id, so no view around it needs one. If
/// it has no id, its place is an id around what is in it.
struct Wrapped<E> {
    element: E,
    spot: Option<Spot>,
    /// Found when it is laid out.
    there: OnceCell<There>,
}

/// The id of a place on the screen.
struct There {
    id: ElementId,
    /// Whether it is the id of the element itself, and not one around what is in it.
    own: bool,
}

impl<E: Element> Wrapped<E> {
    /// The id of its place, once it was told where it stands.
    fn there(&self) -> Option<&There> {
        let spot = self.spot?;
        Some(self.there.get_or_init(|| {
            let place = AROUND.with_borrow(|around| around.place.child(spot.key));
            let own = self.element.id();
            There {
                own: own.is_some(),
                id: own.map_or(place, |id| place.child(Key::hashed(&id))).id(),
            }
        }))
    }

    /// Runs `f` with an id around what is in the element. Its own is there already.
    fn with_id<R>(&mut self, window: &mut Window, f: impl FnOnce(&mut E, &mut Window) -> R) -> R {
        match self.there() {
            Some(There { id, own: false }) => {
                window.with_id(id.clone(), |window| f(&mut self.element, window))
            }
            _ => f(&mut self.element, window),
        }
    }
}

impl<E: Element> Placed for Wrapped<E> {
    fn place(&mut self, spot: Spot) {
        self.spot = Some(spot);
    }
}

impl<E: Element> Element for Wrapped<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        match self.there() {
            Some(there) => there.own.then(|| there.id.clone()),
            None => self.element.id(),
        }
    }

    fn source_location(&self) -> Option<Place> {
        self.element.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let spot = self.spot.unwrap_or(Spot::ONLY);
        self.with_id(window, |element, window| {
            lay_out_at(Some(spot), window, |window| {
                element.request_layout(id, inspector, window, cx)
            })
        })
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.with_id(window, |element, window| {
            element.prepaint(id, inspector, bounds, layout, window, cx)
        })
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.with_id(window, |element, window| {
            element.paint(id, inspector, bounds, layout, prepaint, window, cx);
        });
    }

    fn a11y_role(&self) -> Option<Role> {
        self.element.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.element.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.element.a11y_synthetic_children(prepaint, builder);
    }
}

#[cfg(test)]
mod tests {
    use super::Key;
    use std::collections::HashSet;

    #[test]
    fn items_with_other_names_have_other_keys() {
        let mut keys: Vec<Key> = (0..1000_u32).map(|id| Key::named(&id)).collect();
        // Zeros at the end, names of several parts, and parts that are split elsewhere.
        keys.extend(["", "\0", "\0\0", "12345678", "12345678\0"].map(|name| Key::named(&name)));
        keys.extend([("ab", "c"), ("a", "bc")].map(|name| Key::named(&name)));
        keys.extend([(1, 2), (2, 1)].map(|name: (u64, u64)| Key::named(&name)));
        keys.extend([1, 1 << 64].map(|name: u128| Key::named(&name)));
        let different: HashSet<_> = keys.iter().map(|key| (key.0, key.1)).collect();
        // `1_u128`, `1_u32` and such may be the same, but no list has names of two types.
        assert!(different.len() >= keys.len() - 1, "{}", different.len());
    }

    #[test]
    fn the_same_name_gives_the_same_key() {
        assert_eq!(Key::named(&"Ada"), Key::named(&String::from("Ada")));
        assert_eq!(Key::named(&7_u32), Key::named(&7_usize));
    }
}
