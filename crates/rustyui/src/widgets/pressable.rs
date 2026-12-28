//! Any content as one button.

use super::{
    cover::cover,
    face::Face,
    shared::{Ring, native},
};
use crate::{
    AnyView, Background, BoxStyle, Callback, Color, IntoText, Look, Read, Shadow, Style, THEME,
    View, WordStyle, mount::Spot, raw, style::StyleData,
};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Element, ElementId, GlobalElementId, InspectorElementId,
    InteractiveElement, LayoutId, Pixels, Refineable, Role, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, accesskit, phi, px,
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

    /// How it looks under the pointer. This does not show while the keyboard is in use.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).hover(|it| it.background(0xf4f4f5));
    /// ```
    pub fn hover(mut self, style: impl FnOnce(PressableStyle) -> PressableStyle) -> Self {
        let hover = &mut self.style.more().states.hover;
        *hover = Some(style(PressableStyle(hover.take().unwrap_or_default())).0);
        self
    }

    /// How it looks while the mouse button is held down on it. This goes over the
    /// [`hover`](Self::hover) look.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).pressed(|it| it.opacity(0.7));
    /// ```
    pub fn pressed(mut self, style: impl FnOnce(PressableStyle) -> PressableStyle) -> Self {
        let active = &mut self.style.more().states.active;
        *active = Some(style(PressableStyle(active.take().unwrap_or_default())).0);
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
        native(move |window, _| self.build(window.last_input_was_keyboard()))
    }
}

impl Pressable {
    fn build(mut self, keyboard: bool) -> AnyView {
        let theme = THEME.get();
        self.style.settle();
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
        if let Some(more) = self.style.rare().filter(|_| !disabled) {
            let states = &more.states;
            if let Some(active) = &states.active {
                face.parts().active(|_| active.data().base.clone());
            }
            // While keys are in use GPUI paints no hover but still lays text out with it, so the
            // text would keep the hover colour on the usual background. No hover also leaves the
            // ring alone.
            if let Some(hover) = states.hover.as_ref().filter(|_| !keyboard) {
                face.parts().hover(|_| hover.data().base.clone());
            }
        }
        let on_click = move |_: &ClickEvent, _: &mut Window, _: &mut App| on_press.call(());
        raw(cover(
            face.build(on_click, Unheard(self.child.at(Spot::ONLY))),
        ))
    }
}

/// What [`Pressable::hover`] and [`Pressable::pressed`] may change: colours, the shadow and how
/// solid the box is. None of these moves anything, and nothing else can be written there:
///
/// ```compile_fail,E0599
/// # use rustyui::prelude::*;
/// pressable("Save", text("Save")).hover(|it| it.padding(8));
/// ```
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
#[derive(Default)]
#[must_use = "a style does nothing until it is returned from `hover` or `pressed`"]
pub struct PressableStyle(Look);

impl PressableStyle {
    /// What is behind the content: a colour, or a [`linear_gradient`](crate::linear_gradient).
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).hover(|it| it.background(0xf4f4f5));
    /// ```
    pub fn background(self, background: impl Into<Background>) -> Self {
        Self(self.0.background(background))
    }

    /// The colour of the text inside, except text that has a colour of its own.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).hover(|it| it.color(0x1d4ed8));
    /// ```
    pub fn color(self, color: impl Into<Color>) -> Self {
        Self(self.0.color(color))
    }

    /// The colour of the border, which shows where the box has one.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// let save = pressable("Save", text("Save")).border(1, 0xd4d4d8);
    /// save.hover(|it| it.border_color(0x1d4ed8));
    /// ```
    pub fn border_color(mut self, color: impl Into<Color>) -> Self {
        let style = self.0.style_data();
        style.base.border_color = Some(color.into().hsla());
        self
    }

    /// A shadow under the box.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).hover(|it| it.shadow(Shadow::Medium));
    /// ```
    pub fn shadow(self, shadow: Shadow) -> Self {
        Self(self.0.shadow(shadow))
    }

    /// How solid the box and what is in it are, from 0 for unseen to 1.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// pressable("Save", text("Save")).pressed(|it| it.opacity(0.7));
    /// ```
    pub fn opacity(self, opacity: f32) -> Self {
        Self(self.0.opacity(opacity))
    }
}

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
