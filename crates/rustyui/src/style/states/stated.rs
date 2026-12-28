//! An element of GPUI with the looks that show at times.

use super::{looks::Looks, more::More, pointer::Pointed};
use gpui::{
    A11ySubtreeBuilder, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement, IntoElement, LayoutId, Pixels, Role, StyleRefinement, Window, accesskit,
};
use std::{cell::Cell, rc::Rc};

/// An element of GPUI with the looks that show at times: a scroll, a list, a picture. A box of
/// RustyUI does the same inside [`Frame`](crate::widgets). Without such looks it is not made.
pub(crate) struct Stated<E> {
    inner: E,
    states: Box<More>,
    base: Option<StyleRefinement>,
    /// Is the one of `inner`, or this one, which is made only for an `inner` that has none.
    id: ElementId,
    /// Whether this element made `id`, because `inner` has none.
    made_id: bool,
    /// Where the padding goes, when it is not for `inner` itself.
    room: Option<Room>,
}

/// The padding, the gap and the alignment of a box, for a box in it to use instead. Written while
/// the outer box is laid out, before the inner one.
pub(crate) type Room = Rc<Cell<StyleRefinement>>;

/// Moves what is for a [`Room`] out of `style`.
fn make_room(style: &mut StyleRefinement, room: &Room) {
    room.set(StyleRefinement {
        padding: std::mem::take(&mut style.padding),
        gap: std::mem::take(&mut style.gap),
        align_items: style.align_items.take(),
        ..StyleRefinement::default()
    });
}

impl<E: Element + InteractiveElement> Stated<E> {
    /// Gives `inner` the looks of `states`, if it has any that show at times, or motion.
    pub(crate) fn of(inner: E, states: Option<&More>) -> AnyElementOr<E> {
        let Some(states) = states.filter(|it| it.keeps()) else {
            return AnyElementOr::Plain(inner);
        };
        let (id, made_id) = match Element::id(&inner) {
            Some(id) => (id, false),
            None => ("states".into(), true),
        };
        AnyElementOr::Stated(Box::new(Self {
            inner,
            states: Box::new(states.clone()),
            base: None,
            id,
            made_id,
            room: None,
        }))
    }

    /// The same for a box that gives its padding, as it is now, to one in it.
    pub(crate) fn around(mut inner: E, states: Option<&More>, room: Room) -> AnyElementOr<E> {
        if states.is_none_or(|it| !it.keeps()) {
            make_room(&mut inner.interactivity().base_style, &room);
        }
        let mut element = Self::of(inner, states);
        if let AnyElementOr::Stated(stated) = &mut element {
            stated.room = Some(room);
        }
        element
    }

    /// Pass the id on only when `inner` had one.
    fn given<'a>(&self, id: Option<&'a GlobalElementId>) -> Option<&'a GlobalElementId> {
        id.filter(|_| !self.made_id)
    }
}

/// What [`Stated::of`] gives: the element as it was, or with looks.
pub(crate) enum AnyElementOr<E> {
    Plain(E),
    Stated(Box<Stated<E>>),
}

impl<E: Element + InteractiveElement + 'static> IntoElement for AnyElementOr<E> {
    type Element = gpui::AnyElement;

    fn into_element(self) -> gpui::AnyElement {
        match self {
            Self::Plain(inner) => inner.into_any_element(),
            Self::Stated(stated) => (*stated).into_any_element(),
        }
    }
}

impl<E: Element + InteractiveElement> Element for Stated<E> {
    type RequestLayoutState = (E::RequestLayoutState, Looks);
    type PrepaintState = (E::PrepaintState, Pointed);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut looks = Looks::default();
        if let Some(id) = id {
            let base = self
                .base
                .get_or_insert_with(|| (*self.inner.interactivity().base_style).clone());
            looks = Looks::of_native(base, &self.states, id, false, window, cx);
            let mut style = looks.style(base).clone();
            if let Some(room) = &self.room {
                make_room(&mut style, room);
            }
            *self.inner.interactivity().base_style = style;
        }
        let given = self.given(id);
        let inner = &mut self.inner;
        let (layout, state) = looks.around(|| inner.request_layout(given, inspector, window, cx));
        looks.raise(None);
        (layout, (state, looks))
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (layout, looks): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let given = self.given(id);
        let inner = &mut self.inner;
        // A list lays out its rows only now.
        let (pointed, state) = Pointed::over(Some(&self.states), false, bounds, window, |window| {
            looks.around(|| inner.prepaint(given, inspector, bounds, layout, window, cx))
        });
        (state, pointed)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (layout, looks): &mut Self::RequestLayoutState,
        (prepaint, pointed): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        looks.follow(pointed, window, cx);
        let given = self.given(id);
        self.inner
            .paint(given, inspector, bounds, layout, prepaint, window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        (prepaint, _): &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }
}
