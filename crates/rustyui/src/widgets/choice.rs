//! Choosing one of several options.

use super::shared::{Tone, field, fit, pressable, visual_text};
use crate::{AnyView, Bind, IntoText, View, raw};
use gpui::{InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div};

/// A field that opens a list to choose one value from. `options` holds each value with its text.
pub fn select<T, Text, LabelKind, TextKind>(
    label: impl IntoText<LabelKind>,
    value: impl Into<Bind<T>>,
    options: impl IntoIterator<Item = (T, Text)>,
) -> Select<T>
where
    T: Clone + PartialEq + 'static,
    Text: IntoText<TextKind>,
{
    Select {
        choice: Choice::new(label.into_text(), value.into(), options),
        placeholder: String::new(),
    }
}

/// Made with [`select`].
#[must_use = "a control is only drawn when it is returned or placed inside another widget"]
pub struct Select<T> {
    choice: Choice<T>,
    placeholder: String,
}

impl<T> Select<T> {
    /// Shown while the value is none of the options.
    pub fn placeholder<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.placeholder = text.into_text();
        self
    }

    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.choice.hide_label = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.choice.disabled = disabled;
        self
    }
}

impl<T: Clone + PartialEq + 'static> View for Select<T> {
    fn view(self) -> AnyView {
        let value = self.choice.value.get();
        let nothing_chosen = self
            .choice
            .options
            .iter()
            .all(|(option, _)| *option != value);
        let hint = nothing_chosen.then(|| visual_text(&self.placeholder));
        raw(div().children(hint).child(self.choice.view().0))
    }
}

/// Shows all options at once, to choose one from. `options` holds each value with its text.
pub fn radio_group<T, Text, LabelKind, TextKind>(
    label: impl IntoText<LabelKind>,
    value: impl Into<Bind<T>>,
    options: impl IntoIterator<Item = (T, Text)>,
) -> RadioGroup<T>
where
    T: Clone + PartialEq + 'static,
    Text: IntoText<TextKind>,
{
    RadioGroup(Choice::new(label.into_text(), value.into(), options))
}

/// Made with [`radio_group`].
#[must_use = "a control is only drawn when it is returned or placed inside another widget"]
pub struct RadioGroup<T>(Choice<T>);

impl<T> RadioGroup<T> {
    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.0.hide_label = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.0.disabled = disabled;
        self
    }
}

impl<T: Clone + PartialEq + 'static> View for RadioGroup<T> {
    fn view(self) -> AnyView {
        self.0.view()
    }
}

/// What both controls have in common.
struct Choice<T> {
    label: String,
    value: Bind<T>,
    options: Vec<(T, String)>,
    hide_label: bool,
    disabled: bool,
}

impl<T: Clone + PartialEq + 'static> Choice<T> {
    fn new<Text: IntoText<Kind>, Kind>(
        label: String,
        value: Bind<T>,
        options: impl IntoIterator<Item = (T, Text)>,
    ) -> Self {
        let options = options.into_iter();
        Self {
            label,
            value,
            options: options
                .map(|(value, text)| (value, text.into_text()))
                .collect(),
            hide_label: false,
            disabled: false,
        }
    }

    /// The options as a plain list of radio buttons.
    fn view(self) -> AnyView {
        let current = self.value.get();
        let options = self.options.into_iter().enumerate();
        let buttons = options.map(|(index, (option, text))| {
            let (value, chosen) = (self.value.clone(), option == current);
            fit(pressable(index, Tone::Plain, self.disabled)
                .role(gpui::Role::RadioButton)
                .aria_toggled(chosen.into())
                .accessibility_label(text.clone())
                .on_click(move |_, _, _| value.set(option.clone()))
                .child(div().child(if chosen { "(x)" } else { "( )" }))
                .child(visual_text(&text)))
        });
        let group = div()
            .id("options")
            .role(gpui::Role::RadioGroup)
            .aria_label(self.label.clone())
            .flex()
            .flex_col()
            .children(buttons);
        raw(field(&self.label, self.hide_label, group))
    }
}
