//! Checkboxes and switches.

use super::{
    media::svg_icon,
    shared::{fit, keys_ring, mark, marked, native, visual_text},
};
use crate::{AnyView, Bind, IntoText, Read, THEME, Theme, View, icons, raw};
use gpui::{App, Div, ParentElement, Styled, Window, div, px};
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
    hide_label: bool,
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
            hide_label: false,
        }
    }

    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.hide_label = true;
        self
    }

    /// A disabled control ignores mouse and keyboard and is skipped by Tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl View for Toggle {
    fn view(self) -> AnyView {
        // The bind is read when drawn: a toggle may be made inside `with` of its own value.
        native(move |window, cx| self.build(window, cx))
    }
}

impl Toggle {
    fn build(self, window: &Window, cx: &App) -> AnyView {
        let (on, value, disabled) = (self.value.get(), self.value, self.disabled);
        let theme = &THEME.get();
        let text = (!self.hide_label).then(|| visual_text(&self.label));
        match self.look {
            Look::CheckBox => raw(fit(marked(
                keys_ring(
                    Checkbox::new("toggle")
                        .checked(on)
                        .disabled(disabled)
                        .accessibility_label(self.label)
                        .on_change(move |_, _, _, _| value.set(!value.get())),
                    window,
                    cx,
                ),
                disabled,
                theme,
            )
            .child(check_mark(on, theme))
            .children(text))),
            Look::Switch => raw(fit(marked(
                keys_ring(
                    Switch::new("toggle")
                        .checked(on)
                        .disabled(disabled)
                        .accessibility_label(self.label)
                        .on_change(move |_, _, _, _| value.set(!value.get())),
                    window,
                    cx,
                ),
                disabled,
                theme,
            )
            .child(switch_mark(on, theme))
            .children(text))),
        }
    }
}

fn check_mark(on: bool, theme: &Theme) -> Div {
    mark(on, theme)
        .justify_center()
        .rounded(px(theme.radius.min(4.)))
        .children(on.then(|| svg_icon(icons::path("check"), Some(theme.on_primary), 12.)))
}

fn switch_mark(on: bool, theme: &Theme) -> Div {
    let thumb = if on {
        theme.on_primary
    } else {
        theme.muted_text
    };
    let track = mark(on, theme)
        .mt(px(1.))
        .w(px(32.))
        .h(px(18.))
        .rounded_full()
        .px(px(2.));
    let track = if on { track.justify_end() } else { track };
    track.child(
        div()
            .flex_none()
            .size(px(12.))
            .rounded_full()
            .bg(thumb.hsla()),
    )
}
