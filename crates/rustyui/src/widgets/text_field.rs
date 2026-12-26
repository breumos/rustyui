//! Fields to type in.

use super::shared::{field, field_box, focus_ring, native, use_native, visual_text};
use crate::{AnyView, Bind, Callback, IntoText, View, raw};
use gpui::{InteractiveElement, KeyDownEvent, ParentElement, StatefulInteractiveElement};
use gpui_base::{A11yDisabledExt, TestSupportExt};

/// A field for one line of text. The label is shown above it.
pub fn text_field<Kind>(label: impl IntoText<Kind>, value: impl Into<Bind<String>>) -> TextField {
    TextField {
        label: label.into_text(),
        value: value.into(),
        placeholder: String::new(),
        password: false,
        hide_label: false,
        disabled: false,
        on_submit: Callback::default(),
    }
}

/// Made with [`text_field`].
#[must_use = "a field is only drawn when it is returned or placed inside another widget"]
pub struct TextField {
    label: String,
    value: Bind<String>,
    placeholder: String,
    password: bool,
    hide_label: bool,
    disabled: bool,
    on_submit: Callback,
}

impl TextField {
    /// An example, shown while the field is empty.
    pub fn placeholder<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.placeholder = text.into_text();
        self
    }

    /// Hides what is typed.
    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }

    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.hide_label = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Runs `f` on Enter.
    pub fn on_submit(mut self, f: impl Fn() + 'static) -> Self {
        self.on_submit = Callback::new(move |()| f());
        self
    }
}

impl View for TextField {
    fn view(self) -> AnyView {
        let role = if self.password {
            gpui::Role::PasswordInput
        } else {
            gpui::Role::TextInput
        };
        let on_submit = self.on_submit;
        simple_field(SimpleField {
            role,
            label: self.label,
            value: self.value,
            placeholder: self.placeholder,
            hide_label: self.hide_label,
            disabled: self.disabled,
            on_enter: Box::new(move |_| on_submit.call(())),
        })
    }
}

/// A field for several lines of text. The label is shown above it.
pub fn text_area<Kind>(label: impl IntoText<Kind>, value: impl Into<Bind<String>>) -> TextArea {
    TextArea {
        label: label.into_text(),
        value: value.into(),
        placeholder: String::new(),
        rows: 3,
        hide_label: false,
        disabled: false,
    }
}

/// Made with [`text_area`].
#[must_use = "a field is only drawn when it is returned or placed inside another widget"]
pub struct TextArea {
    label: String,
    value: Bind<String>,
    placeholder: String,
    rows: usize,
    hide_label: bool,
    disabled: bool,
}

impl TextArea {
    /// An example, shown while the field is empty.
    pub fn placeholder<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.placeholder = text.into_text();
        self
    }

    /// The height in lines of text. The default is 3.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.hide_label = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl View for TextArea {
    fn view(self) -> AnyView {
        simple_field(SimpleField {
            role: gpui::Role::MultilineTextInput,
            label: self.label,
            value: self.value,
            placeholder: self.placeholder,
            hide_label: self.hide_label,
            disabled: self.disabled,
            on_enter: Box::new(|value| {
                let mut text = value.get();
                text.push('\n');
                value.set(text);
            }),
        })
    }
}

type OnEnter = Box<dyn Fn(&Bind<String>)>;

/// A stand-in until the fields use `gpui-base`'s editor: typing at the end, Backspace and Enter.
struct SimpleField {
    role: gpui::Role,
    label: String,
    value: Bind<String>,
    placeholder: String,
    hide_label: bool,
    disabled: bool,
    on_enter: OnEnter,
}

fn simple_field(props: SimpleField) -> AnyView {
    native(move |_, cx| {
        let focus = use_native(|| cx.focus_handle().tab_stop(true));
        let SimpleField {
            value, on_enter, ..
        } = props;
        let content = value.get();
        let shown = match (props.role, content.is_empty()) {
            (_, true) => props.placeholder.clone(),
            (gpui::Role::PasswordInput, _) => "*".repeat(content.chars().count()),
            _ => content.clone(),
        };

        let mut input = field_box(props.disabled)
            .id("field")
            .role(props.role)
            .aria_label(props.label.clone())
            .aria_value(content)
            .aria_placeholder(props.placeholder)
            .test_support()
            .child(visual_text(&shown));
        if !props.disabled {
            input = input
                .track_focus(&focus)
                .focus(focus_ring)
                .on_click(move |_, window, cx| window.focus(&focus, cx))
                .on_key_down(move |event, _, _| edit(&value, event, &on_enter));
        }
        raw(field(
            &props.label,
            props.hide_label,
            input.a11y_disabled(props.disabled),
        ))
    })
}

fn edit(value: &Bind<String>, event: &KeyDownEvent, on_enter: &dyn Fn(&Bind<String>)) {
    let mut text = value.get();
    match (event.keystroke.key.as_str(), &event.keystroke.key_char) {
        ("enter", _) => return on_enter(value),
        ("backspace", _) => {
            text.pop();
        }
        ("tab", _) | (_, None) => return,
        (_, Some(typed)) => text.push_str(typed),
    }
    value.set(text);
}
