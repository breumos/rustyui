//! Checkboxes and switches.

use super::shared::{Tone, fit, pressable, visual_text};
use crate::{AnyView, Bind, IntoText, View, raw};
use gpui::{ParentElement, StatefulInteractiveElement, div};

/// A box to tick.
pub fn checkbox<Kind>(label: impl IntoText<Kind>, value: impl Into<Bind<bool>>) -> Toggle {
    Toggle::new(gpui::Role::CheckBox, label.into_text(), value.into())
}

/// A switch, for a setting that takes effect at once.
pub fn switch<Kind>(label: impl IntoText<Kind>, value: impl Into<Bind<bool>>) -> Toggle {
    Toggle::new(gpui::Role::Switch, label.into_text(), value.into())
}

/// A [`checkbox`] or a [`switch`].
#[must_use = "a control is only drawn when it is returned or placed inside another widget"]
pub struct Toggle {
    role: gpui::Role,
    label: String,
    value: Bind<bool>,
    disabled: bool,
}

impl Toggle {
    fn new(role: gpui::Role, label: String, value: Bind<bool>) -> Self {
        Self {
            role,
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
        let (on, value) = (self.value.get(), self.value);
        raw(fit(pressable("toggle", Tone::Plain, self.disabled)
            .role(self.role)
            .aria_toggled(on.into())
            .accessibility_label(self.label.clone())
            .on_click(move |_, _, _| value.set(!value.get()))
            .child(div().child(if on { "[x]" } else { "[ ]" }))
            .child(visual_text(&self.label))))
    }
}
