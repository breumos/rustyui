//! Placing widgets into GPUI.

use crate::{
    AnyView,
    runtime::{self, Memory, Place, Scope},
};
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Element, ElementId, Entity, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Render, SharedString, Window,
};
use std::{cell::RefCell, rc::Rc};

/// The props of a widget, and how to build it from them. `#[widget]` implements this.
#[doc(hidden)]
pub trait Widget: Sized + 'static {
    fn build(self, window: &mut Window, cx: &mut App) -> AnyView;
}

/// Places a widget on the screen. It gets its own state and is drawn again on its own.
#[doc(hidden)]
pub fn mount<W: Widget>(widget: W) -> AnyView {
    AnyView(MountedWidget(Some(widget)).into_any_element())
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

/// The GPUI entity behind one widget on the screen.
struct Host<W> {
    memory: Rc<RefCell<Memory>>,
    /// The parent passes new props each time it is drawn.
    props: Option<W>,
}

impl<W: Widget> Render for Host<W> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let props = self
            .props
            .take()
            .expect("the parent passes props on every build");
        runtime::build_widget(&self.memory, cx.entity_id(), || props.build(window, cx)).0
    }
}

/// Finds or makes the [`Host`] for its place on the screen, and draws it there.
struct MountedWidget<W>(Option<W>);

impl<W: Widget> Element for MountedWidget<W> {
    type RequestLayoutState = (AnyElement, Rc<Scope>);
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        let name = SharedString::new_static(std::any::type_name::<W>());
        Some(ElementId::Name(name))
    }

    fn source_location(&self) -> Option<Place> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, (AnyElement, Rc<Scope>)) {
        let id = id.expect("the element has an id");
        let host = window.with_element_state(id, |host: Option<Entity<Host<W>>>, _| {
            let host = host.unwrap_or_else(|| {
                cx.new(|_| Host {
                    memory: Rc::new(RefCell::new(Memory::new())),
                    props: None,
                })
            });
            (host.clone(), host)
        });
        let scope = host.update(cx, |host, _| {
            host.props = self.0.take();
            host.memory.borrow().scope()
        });
        let _scope = runtime::enter(&scope);
        let mut element = host.into_any_element();
        (element.request_layout(window, cx), (element, scope))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (element, scope): &mut (AnyElement, Rc<Scope>),
        window: &mut Window,
        cx: &mut App,
    ) {
        // The rows of a list are built in here.
        let _scope = runtime::enter(scope);
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (element, _): &mut (AnyElement, Rc<Scope>),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

/// Gives a child its own identity, so state follows it when its siblings change.
pub(crate) struct Slot {
    key: ElementId,
    child: AnyElement,
}

impl Slot {
    pub(crate) fn new(key: impl Into<ElementId>, child: AnyElement) -> Self {
        Self {
            key: key.into(),
            child,
        }
    }
}

impl Element for Slot {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.key.clone())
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
        (self.child.request_layout(window, cx), ())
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
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}
