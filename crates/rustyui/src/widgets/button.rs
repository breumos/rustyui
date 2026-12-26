//! Buttons and links.

use super::{
    media,
    shared::{Tone, fit, pressable, visual_text},
};
use crate::{AnyView, Callback, IntoText, Read, THEME, View, icons, raw};
use gpui::{ParentElement, SharedString, Styled, px};

/// A button with a text. Give it an action with `.on_press(f)`.
pub fn button<Kind>(text: impl IntoText<Kind>) -> Button {
    Button::new(text.into_text(), None)
}

/// A button with only an icon. `name` says what it does, for screen readers.
#[track_caller]
pub fn icon_button<Kind>(icon: &str, name: impl IntoText<Kind>) -> Button {
    Button::new(name.into_text(), Some(icons::path(icon)))
}

/// A [`button`] or an [`icon_button`].
#[must_use = "a button is only drawn when it is returned or placed inside another widget"]
pub struct Button {
    name: String,
    icon: Option<SharedString>,
    tone: Tone,
    disabled: bool,
    on_press: Callback,
}

impl Button {
    fn new(name: String, icon: Option<SharedString>) -> Self {
        Self {
            name,
            // An icon has no box around it unless it is the main action.
            tone: if icon.is_some() {
                Tone::Plain
            } else {
                Tone::Secondary
            },
            icon,
            disabled: false,
            on_press: Callback::default(),
        }
    }

    /// Runs `f` on a click, Enter or Space.
    pub fn on_press(mut self, f: impl Fn() + 'static) -> Self {
        self.on_press = Callback::new(move |()| f());
        self
    }

    /// Marks the main action of the screen.
    pub fn primary(mut self) -> Self {
        self.tone = Tone::Primary;
        self
    }

    /// Marks an action that destroys something.
    pub fn danger(mut self) -> Self {
        self.tone = Tone::Danger;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl View for Button {
    fn view(self) -> AnyView {
        let on_press = self.on_press;
        let button = pressable("button", self.tone, self.disabled)
            .accessibility_label(self.name.clone())
            .on_click(move |_, _, _| on_press.call(()));
        raw(fit(match self.icon {
            Some(icon) => button
                .w(px(super::shared::CONTROL_HEIGHT))
                .px_0()
                .child(media::svg_icon(icon, None, 16.)),
            None => button.child(visual_text(&self.name)),
        }))
    }
}

/// A link that opens `address` in the browser.
pub fn link<Kind>(text: impl IntoText<Kind>, address: impl Into<String>) -> Link {
    Link {
        text: text.into_text(),
        address: address.into(),
        disabled: false,
        on_press: None,
    }
}

/// Made with [`link`].
#[must_use = "a link is only drawn when it is returned or placed inside another widget"]
pub struct Link {
    text: String,
    address: String,
    disabled: bool,
    on_press: Option<Callback>,
}

impl Link {
    /// Runs `f` instead of opening the address.
    pub fn on_press(mut self, f: impl Fn() + 'static) -> Self {
        self.on_press = Some(Callback::new(move |()| f()));
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl View for Link {
    fn view(self) -> AnyView {
        let Self {
            address, on_press, ..
        } = self;
        raw(fit(pressable("link", Tone::Plain, self.disabled)
            .role(gpui::Role::Link)
            .accessibility_label(self.text.clone())
            .text_color(THEME.get().primary.hsla())
            .on_click(move |_, _, cx| match &on_press {
                Some(on_press) => on_press.call(()),
                None => cx.open_url(&address),
            })
            .child(visual_text(&self.text))))
    }
}
