//! Parts that several built-in widgets use.

use crate::{AnyView, Color, Read, THEME, runtime};
use gpui::{
    App, BoxShadow, Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px,
};
use gpui_base::{Button, TestTextExt};
use std::panic::Location;

/// The height of buttons and fields.
pub(super) const CONTROL_HEIGHT: f32 = 32.;

/// A widget that needs GPUI's window and context, for example to create an entity.
///
/// `build` runs as a widget of its own: it may call hooks and [`use_native`], and it is run again
/// when a value it reads changes.
pub(super) fn native(build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static) -> AnyView {
    runtime::mount_fn(build)
}

/// Keeps a GPUI handle, such as an entity or a focus handle, for as long as the widget is on the
/// screen: `let focus = use_native(|| cx.focus_handle());`.
#[track_caller]
pub(super) fn use_native<V: Clone + 'static>(init: impl FnOnce() -> V) -> V {
    runtime::slot(Location::caller(), init)
}

/// The colours of a control.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Tone {
    /// The usual button.
    #[default]
    Secondary,
    /// The main action.
    Primary,
    /// An action that destroys something.
    Danger,
    /// No background until the pointer is over it, for icons and rows.
    Plain,
}

/// A themed button without content, ready for `.accessibility_label()`, `.on_click()` and
/// `.child()`. It handles Enter and Space, shows a ring on keyboard focus, and looks and acts
/// disabled when asked to.
pub(super) fn pressable(id: impl Into<ElementId>, tone: Tone, disabled: bool) -> Button {
    let theme = THEME.get();
    let (background, text) = match tone {
        Tone::Secondary => (Some(theme.surface), theme.text),
        Tone::Primary => (Some(theme.primary), theme.on_primary),
        Tone::Danger => (Some(theme.danger), theme.on_danger),
        Tone::Plain => (None, theme.text),
    };
    // Mixing in some of the text colour works on light and dark backgrounds.
    let tinted = |amount: f32| {
        let tint = text.hsla().opacity(amount);
        background.map_or(tint, |color| color.hsla().blend(tint))
    };
    let (hovered, pressed) = (tinted(0.08), tinted(0.16));

    let mut button = Button::new(id)
        .disabled(disabled)
        .styles(|styles| styles.disabled(|style| style.opacity(0.5).cursor_not_allowed()))
        .flex_none()
        .h(px(CONTROL_HEIGHT))
        .gap(px(6.))
        .px(px(12.))
        .rounded(px(theme.radius))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_color(text.hsla())
        .focus_visible(focus_ring);
    if let Some(background) = background {
        button = button.bg(background.hsla());
    }
    if tone == Tone::Secondary {
        button = button.border_color(theme.border.hsla());
    }
    if !disabled {
        button = button
            .cursor_pointer()
            .hover(|style| style.bg(hovered))
            .active(|style| style.bg(pressed));
    }
    button
}

/// The look of the control that has the keyboard. Use it as `.focus_visible(focus_ring)`, or as
/// `.focus(focus_ring)` for a control that takes typing.
pub(super) fn focus_ring(style: StyleRefinement) -> StyleRefinement {
    let theme = THEME.get();
    // Shadows take no room, so nothing moves when the focus does. The last one is on top.
    let ring = |color: Color, width: f32| {
        let mut ring = BoxShadow::new(px(0.), px(0.), color.hsla());
        ring.spread_radius = px(width);
        ring
    };
    style.shadow(vec![ring(theme.focus, 4.), ring(theme.background, 2.)])
}

/// Keeps a control at its own size, where a column would make it as wide as itself. In a row it
/// stands at the bottom, in line with fields that have their label above.
pub(super) fn fit(control: impl IntoElement) -> Div {
    div().flex().flex_none().items_end().child(control)
}

/// A field with its label above it. The control must carry the label for screen readers itself.
pub(super) fn field(label: &str, hide_label: bool, control: impl IntoElement) -> Div {
    let field = div().flex().flex_col().min_w(px(200.)).gap(px(4.));
    let field = if hide_label {
        field
    } else {
        field.child(visual_text(label).font_weight(FontWeight::MEDIUM))
    };
    field.child(control)
}

/// The frame around something to type in or choose from.
pub(super) fn field_box(disabled: bool) -> Div {
    let theme = THEME.get();
    let field = div()
        .flex()
        .items_center()
        .min_h(px(CONTROL_HEIGHT))
        .px(px(8.))
        .rounded(px(theme.radius))
        .border_1()
        .border_color(theme.border.hsla())
        .bg(theme.background.hsla());
    if disabled {
        field.opacity(0.5).cursor_not_allowed()
    } else {
        field
    }
}

/// The frame of something above the page: a dialog, a list of options or a message.
pub(super) fn panel() -> Div {
    let theme = THEME.get();
    div()
        .flex()
        .flex_col()
        .rounded(px(theme.radius * 1.5))
        .border_1()
        .border_color(theme.border.hsla())
        .bg(theme.background.hsla())
        .text_color(theme.text.hsla())
        .shadow_lg()
}

/// Text that tests can find and screen readers skip, for a control that carries the text itself.
pub(super) fn visual_text(text: &str) -> Div {
    let text = text.to_string();
    div().child(div().child(text.clone()).test_text(text))
}
