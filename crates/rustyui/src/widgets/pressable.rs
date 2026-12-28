//! Any content as one button.

use super::{
    cover::cover,
    face::Face,
    layout::{raised, z_index},
    shared::{Ring, native},
};
use crate::{
    AnyView, Callback, IntoText, Look, Read, StateStyle, Style, THEME, View,
    mount::Spot,
    raw,
    style::{StyleData, states::refine},
};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Element, ElementId, GlobalElementId, InspectorElementId,
    LayoutId, Pixels, Refineable, Role, StyleRefinement, Styled, Window, accesskit, phi, px,
};
use std::panic::Location;

/// Makes any content one button. `name` says what it does: screen readers read it, and nothing of
/// the content. Do not put a control inside.
///
/// It is a box like a [`column`](crate::column), with the [`Style`] methods. It has no look of its
/// own but the pointer cursor, rounded corners, the focus ring and fading while disabled. A click,
/// Enter or Space presses it.
///
/// ```
/// use rustyui::prelude::*;
///
/// let card = column((text("Invoices").bold(), text("3 to pay")));
/// pressable("Open invoices", card)
///     .on_press(|| println!("open"))
///     .padding(16)
///     .border(1, 0xd4d4d8)
///     .hover(|it| it.background(0xf4f4f5).shadow(Shadow::Small))
///     .pressed(|it| it.background(0xe4e4e7));
/// ```
pub fn pressable<Kind>(name: impl IntoText<Kind>, child: impl View) -> Pressable {
    Pressable {
        name: name.into_text(),
        child: child.view(),
        style: Box::default(),
        disabled: false,
        on_press: Callback::default(),
    }
}

/// Made with [`pressable`].
///
/// ```
/// use rustyui::{Pressable, prelude::*};
///
/// fn tile(name: &str) -> Pressable {
///     pressable(name, text(name)).padding(8)
/// }
/// ```
#[must_use = "a button is only drawn when it is returned or placed inside another widget"]
pub struct Pressable {
    name: String,
    child: AnyView,
    style: Box<StyleData>,
    disabled: bool,
    on_press: Callback,
}

impl Pressable {
    /// Runs `f` on a click, Enter or Space.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).on_press(|| println!("saved"));
    /// ```
    pub fn on_press(mut self, f: impl Fn() + 'static) -> Self {
        self.on_press = Callback::new(move |()| f());
        self
    }

    /// A disabled control ignores mouse and keyboard and is skipped by Tab.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).disabled(true);
    /// ```
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// How it looks while the mouse button is held down on it: the same as
    /// [`active`](StateStyle::active).
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).pressed(|it| it.opacity(0.7));
    /// ```
    pub fn pressed(self, style: impl FnOnce(Look) -> Look) -> Self {
        self.active(style)
    }

    /// How it looks while the keyboard is on it. This replaces the ring that shows there.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).focus_visible(|it| it.border(2, 0x1d4ed8));
    /// ```
    pub fn focus_visible(mut self, style: impl FnOnce(Look) -> Look) -> Self {
        refine(&mut self.style.more().states.focus_visible, style);
        self
    }
}

impl Style for Pressable {
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.style
    }
}

impl View for Pressable {
    fn view(self) -> AnyView {
        native(move |_, _| self.build())
    }
}

impl Pressable {
    fn build(mut self) -> AnyView {
        let theme = THEME.get();
        self.style.settle();
        let z = z_index(&self.style);
        let own = &self.style.base;
        let shadows = own.box_shadow.clone();
        let on_press = self.on_press;
        let disabled = self.disabled;
        // The content starts at the top as in a column, and keeps its usual lines.
        let mut style = StyleRefinement::default()
            .flex()
            .flex_col()
            .items_stretch()
            .justify_start()
            .line_height(phi())
            .rounded(px(theme.radius));
        if !disabled {
            style = style.cursor_pointer();
        }
        style.refine(own);
        if disabled {
            style = style.opacity(0.5).cursor_not_allowed();
        }
        // The ring goes on top of the shadow of the box, not in its place.
        let ring = Ring::over(&theme, shadows.unwrap_or_default());
        let mut face = Face::new("pressable", Role::Button, self.name.into(), disabled, ring);
        *face.parts().style() = style;
        if let Some(more) = self.style.rare() {
            face.looks((!more.states.is_empty()).then(|| Box::new(more.states.clone())));
        }
        let on_click = move |_: &ClickEvent, _: &mut Window, _: &mut App| on_press.call(());
        raised(
            raw(cover(
                face.build(on_click, Unheard(self.child.at(Spot::ONLY))),
            )),
            z,
        )
    }
}

/// What the closure of [`hover`](StateStyle::hover), [`active`](StateStyle::active) and
/// [`focus_visible`](Pressable::focus_visible) gets. It is a [`Look`], with all styles.
///
/// A look used in several places is a plain function:
///
/// ```
/// use rustyui::{PressableStyle, prelude::*};
///
/// fn lifted(it: PressableStyle) -> PressableStyle {
///     it.shadow(Shadow::Medium)
/// }
///
/// pressable("Save", text("Save")).hover(lifted);
/// ```
pub type PressableStyle = Look;

/// The content of a button, which screen readers skip: the button says its name.
struct Unheard(AnyElement);

impl Element for Unheard {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some("content".into())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::GenericContainer)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        // AccessKit leaves out a hidden node and all that is in it.
        node.set_hidden();
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.0.request_layout(window, cx), ())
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
        self.0.prepaint(window, cx);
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
        self.0.paint(window, cx);
    }
}
