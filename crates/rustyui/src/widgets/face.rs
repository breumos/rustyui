//! The parts of a button.

use super::{
    shared::{Look, Ring},
    text::Label,
};
use crate::mount::{Placed, Spot, id_at, lay_out_at};
use gpui::{
    A11ySubtreeBuilder, App, Bounds, ClickEvent, Div, DivFrameState, Element, ElementId,
    FocusHandle, GlobalElementId, Hitbox, InspectorElementId, InteractiveElement, Interactivity,
    IntoElement, KeyDownEvent, LayoutId, MouseButton, ParentElement, Pixels, Role, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, accesskit, div,
};
use gpui_base::{A11yDisabledExt, ObservedElement, TestSupportExt};
use std::{cell::OnceCell, panic::Location};

/// The element of a button with its accessibility state.
type Body = <ObservedElement<Plate> as A11yDisabledExt>::Output;

/// A light button while it is made. It is the one box a button draws, set up where it stays
/// instead of through a builder that moves a large value on every call.
pub(super) struct Face {
    frame: Div,
    disabled: bool,
    /// The ring that shows while the keyboard is on the button.
    ring: Ring,
    /// The handle the button is given instead of making one, and whether Tab stops at it.
    handle: Option<(FocusHandle, bool)>,
}

/// What GPUI's methods write to, where it is.
pub(super) struct Parts<'a>(&'a mut Interactivity);

impl Styled for Parts<'_> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.0.base_style
    }
}

impl InteractiveElement for Parts<'_> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.0
    }
}

impl StatefulInteractiveElement for Parts<'_> {}

/// What makes a button a tab of a bar: the handle that the bar moves the focus with, and where
/// the tab stands.
pub(super) struct Seat {
    pub handle: FocusHandle,
    pub index: usize,
    pub count: usize,
    pub open: bool,
}

/// What a click does.
pub(super) trait OnClick: Fn(&ClickEvent, &mut Window, &mut App) + 'static {}
impl<F: Fn(&ClickEvent, &mut Window, &mut App) + 'static> OnClick for F {}

impl Face {
    pub(super) fn new(
        id: impl Into<ElementId>,
        role: Role,
        name: SharedString,
        disabled: bool,
        ring: Ring,
    ) -> Self {
        let mut face = Self {
            frame: div(),
            disabled,
            ring,
            handle: None,
        };
        face.parts().0.element_id = Some(id.into());
        face.parts().role(role).aria_label(name);
        face
    }

    /// The look of the button and what else it is.
    pub(super) fn parts(&mut self) -> Parts<'_> {
        Parts(self.frame.interactivity())
    }

    /// The backgrounds of a button of `tone`, also under the pointer and while pressed.
    pub(super) fn point(&mut self, look: &Look) {
        if !self.disabled {
            self.parts()
                .hover(|style| style.bg(look.hover))
                .active(|style| style.bg(look.active));
        }
    }

    /// Makes the button a tab of a bar.
    pub(super) fn sit(&mut self, seat: Seat) {
        self.parts()
            .aria_selected(seat.open)
            .aria_position_in_set(seat.index)
            .aria_size_of_set(seat.count);
        self.handle = Some((seat.handle, seat.open));
    }

    /// The button around `child`.
    pub(super) fn build(mut self, on_click: impl OnClick, child: impl IntoElement) -> Control {
        self.frame = self.frame.child(child);
        self.finish(on_click, None)
    }

    /// The button with this text.
    pub(super) fn with_label(self, on_click: impl OnClick, text: SharedString) -> Control {
        self.finish(on_click, Some(Label::new(text)))
    }

    fn finish(mut self, on_click: impl OnClick, label: Option<Label>) -> Control {
        let disabled = self.disabled;
        let Parts(interactivity) = self.parts();
        if disabled {
            interactivity.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        } else {
            interactivity.on_key_down(claim_enter);
            interactivity.on_click(on_click);
        }
        let plate = Plate {
            frame: self.frame,
            label,
        };
        Control {
            inner: Some(plate.test_support().a11y_disabled(disabled)),
            disabled,
            ring: Some(self.ring),
            handle: self.handle,
            spot: None,
            id: OnceCell::new(),
        }
    }
}

/// Keeps an unmodified Enter for the button, so a dialog around it does not confirm too.
fn claim_enter(event: &KeyDownEvent, window: &mut Window, _: &mut App) {
    if event.keystroke.key == "enter" && !event.keystroke.modifiers.modified() {
        window.prevent_default();
    }
}

/// A control that can be reached with Tab. It makes its own focus handle, which a plain `div`
/// would only do where tests cannot see it, and takes it away while the control is disabled
/// unless the control has the focus, so Tab can still leave it.
pub(super) struct Control {
    inner: Option<Body>,
    disabled: bool,
    ring: Option<Ring>,
    /// The handle the control is given instead of making one, and whether Tab stops at it.
    handle: Option<(FocusHandle, bool)>,
    spot: Option<Spot>,
    /// Found when it is laid out.
    id: OnceCell<ElementId>,
}

impl Placed for Control {
    fn place(&mut self, spot: Spot) {
        self.spot = Some(spot);
    }
}

impl Element for Control {
    type RequestLayoutState = <Body as Element>::RequestLayoutState;
    type PrepaintState = <Body as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        let id = self.id.get_or_init(|| {
            let own = self.inner.as_ref().and_then(Element::id);
            let own = own.expect("a control is made with an id");
            self.spot.map_or(own.clone(), |spot| id_at(spot, &own))
        });
        Some(id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.inner.as_ref().and_then(Element::source_location)
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut inner = self.inner.take().expect("a control is laid out once");
        if let Some(id) = id {
            let (handle, stop) = match self.handle.take() {
                Some(given) => given,
                None => {
                    let handle = window.with_element_state(id, |held: Option<FocusHandle>, _| {
                        let handle = held.unwrap_or_else(|| cx.focus_handle());
                        (handle.clone(), handle)
                    });
                    (handle, true)
                }
            };
            let focused = handle.is_focused(window);
            if !self.disabled || focused {
                inner = inner.track_focus(&handle.tab_index(0).tab_stop(stop && !self.disabled));
            }
            if let Some(ring) = self.ring.take()
                && focused
                && window.last_input_was_keyboard()
            {
                inner = inner.focus_visible(|style| ring.style(style));
            }
        }
        let spot = self.spot.unwrap_or(Spot::ONLY);
        let laid_out = lay_out_at(Some(spot), window, |window| {
            inner.request_layout(id, inspector, window, cx)
        });
        self.inner = Some(inner);
        laid_out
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
        self.inner
            .as_mut()
            .expect("a control is laid out before it is painted")
            .prepaint(id, inspector, bounds, layout, window, cx)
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
        self.inner
            .as_mut()
            .expect("a control is laid out before it is painted")
            .paint(id, inspector, bounds, layout, prepaint, window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        self.inner.as_ref().and_then(Element::a11y_role)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        if let Some(inner) = &self.inner {
            inner.write_a11y_info(node);
        }
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        if let Some(inner) = &mut self.inner {
            inner.a11y_synthetic_children(prepaint, builder);
        }
    }
}

/// The one box of a button. Its text is part of it, so it needs no box of its own.
pub(super) struct Plate {
    frame: Div,
    label: Option<Label>,
}

impl InteractiveElement for Plate {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.frame.interactivity()
    }
}

impl Element for Plate {
    /// Of the `div`, where it lays out a child.
    type RequestLayoutState = Option<DivFrameState>;
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.frame)
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.frame.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.frame.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.frame.write_a11y_info(node);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Option<DivFrameState>) {
        let Some(label) = &mut self.label else {
            let (layout, state) = self.frame.request_layout(id, inspector, window, cx);
            return (layout, Some(state));
        };
        let interactivity = self.frame.interactivity();
        let layout = interactivity.request_layout(id, inspector, window, cx, |style, window, _| {
            label.request_layout(style, window)
        });
        (layout, None)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Option<DivFrameState>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Hitbox> {
        if let Some(state) = state {
            let frame = &mut self.frame;
            return frame.prepaint(id, inspector, bounds, state, window, cx);
        }
        let (label, size) = (&mut self.label, bounds.size);
        let interactivity = self.frame.interactivity();
        interactivity.prepaint(
            id,
            inspector,
            bounds,
            size,
            window,
            cx,
            |style, _, hitbox, window, cx| {
                if let Some(label) = label {
                    label.prepaint(bounds, style, window, cx);
                }
                hitbox
            },
        )
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Option<DivFrameState>,
        hitbox: &mut Option<Hitbox>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(state) = state {
            let frame = &mut self.frame;
            return frame.paint(id, inspector, bounds, state, hitbox, window, cx);
        }
        let (label, hitbox) = (&self.label, hitbox.as_ref());
        let interactivity = self.frame.interactivity();
        interactivity.paint(
            id,
            inspector,
            bounds,
            hitbox,
            window,
            cx,
            |_, window, cx| {
                if let Some(label) = label {
                    label.paint(window, cx);
                }
            },
        );
    }
}
