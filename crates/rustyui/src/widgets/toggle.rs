//! Checkboxes and switches.

use super::{
    media::svg_icon,
    shared::{CONTROL_HEIGHT, fit, focus_ring, native, tints, visual_text},
};
use crate::{AnyView, Bind, Color, IntoText, Read, THEME, View, icons, raw};
use gpui::{Div, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div, px};
use gpui_base::{Checkbox, Switch};

/// A box to tick.
pub fn checkbox<Kind>(label: impl IntoText<Kind>, value: impl Into<Bind<bool>>) -> Toggle {
    Toggle::new(Look::CheckBox, label.into_text(), value.into())
}

/// A switch, for a setting that takes effect at once.
pub fn switch<Kind>(label: impl IntoText<Kind>, value: impl Into<Bind<bool>>) -> Toggle {
    Toggle::new(Look::Switch, label.into_text(), value.into())
}

/// A [`checkbox`] or a [`switch`].
#[must_use = "a control is only drawn when it is returned or placed inside another widget"]
pub struct Toggle {
    look: Look,
    label: String,
    value: Bind<bool>,
    disabled: bool,
}

#[derive(Clone, Copy)]
enum Look {
    CheckBox,
    Switch,
}

impl Toggle {
    fn new(look: Look, label: String, value: Bind<bool>) -> Self {
        Self {
            look,
            label,
            value,
            disabled: false,
        }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl View for Toggle {
    fn view(self) -> AnyView {
        // The bind is read when drawn: a toggle may be made inside `with` of its own value.
        native(move |_, _| self.build())
    }
}

impl Toggle {
    fn build(self) -> AnyView {
        let (on, value, disabled) = (self.value.get(), self.value, self.disabled);
        let text = visual_text(&self.label);
        match self.look {
            Look::CheckBox => raw(fit(marked(
                Checkbox::new("toggle")
                    .checked(on)
                    .disabled(disabled)
                    .accessibility_label(self.label)
                    .on_change(move |_, _, _, _| value.set(!value.get()))
                    .focus_visible(focus_ring),
                disabled,
            )
            .child(check_mark(on))
            .child(text))),
            Look::Switch => raw(fit(marked(
                Switch::new("toggle")
                    .checked(on)
                    .disabled(disabled)
                    .accessibility_label(self.label)
                    .on_change(move |_, _, _, _| value.set(!value.get()))
                    .focus_visible(focus_ring),
                disabled,
            )
            .child(switch_mark(on))
            .child(text))),
        }
    }
}

/// The look shared by controls that are a small mark followed by their text.
pub(super) fn marked<Control>(control: Control, disabled: bool) -> Control
where
    Control: Styled + StatefulInteractiveElement,
{
    let control = control
        .flex()
        .items_center()
        .gap(px(8.))
        .h(px(CONTROL_HEIGHT))
        // Room around the mark for the hover look, without moving it.
        .px(px(4.))
        .mx(px(-4.))
        .rounded(px(THEME.get().radius));
    if disabled {
        control.opacity(0.5).cursor_not_allowed()
    } else {
        let (hovered, pressed) = tints();
        control
            .cursor_pointer()
            .hover(|style| style.bg(hovered))
            .active(|style| style.bg(pressed))
    }
}

/// The frame of a mark: filled with the main colour while it is on.
pub(super) fn mark(on: bool) -> Div {
    let theme = THEME.get();
    let (fill, line): (Color, Color) = if on {
        (theme.primary, theme.primary)
    } else {
        (theme.background, theme.muted_text)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .size(px(16.))
        .border_1()
        .border_color(line.hsla())
        .bg(fill.hsla())
}

fn check_mark(on: bool) -> Div {
    let color = THEME.get().on_primary;
    mark(on)
        .justify_center()
        .rounded(px(THEME.get().radius.min(4.)))
        .children(on.then(|| svg_icon(icons::path("check"), Some(color), 12.)))
}

fn switch_mark(on: bool) -> Div {
    let theme = THEME.get();
    let thumb = if on {
        theme.on_primary
    } else {
        theme.muted_text
    };
    let track = mark(on).w(px(32.)).h(px(18.)).rounded_full().px(px(2.));
    let track = if on { track.justify_end() } else { track };
    track.child(
        div()
            .flex_none()
            .size(px(12.))
            .rounded_full()
            .bg(thumb.hsla()),
    )
}
