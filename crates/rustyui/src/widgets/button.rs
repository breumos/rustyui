//! Buttons and links.

use super::{
    layout::grown,
    media,
    shared::{Tone, control_height, fit, pressable_in, scaled, visual_text},
};
use crate::{AnyView, Callback, IntoText, Length, Read, THEME, View, icons, raw};
use gpui::{
    App, InteractiveElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, phi,
    px, transparent_black,
};
use gpui_base::TestTextExt;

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
    size: Size,
    width: Option<Length>,
    grow: bool,
}

#[derive(Clone, Copy)]
enum Size {
    Small,
    Medium,
    Large,
}

impl Button {
    fn new(name: String, icon: Option<SharedString>) -> Self {
        Self {
            name,
            // An icon has no box around it unless it is primary or danger.
            tone: if icon.is_some() {
                Tone::Plain
            } else {
                Tone::Secondary
            },
            icon,
            disabled: false,
            on_press: Callback::default(),
            size: Size::Medium,
            width: None,
            grow: false,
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

    /// A disabled control ignores mouse and keyboard and is skipped by Tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Lower, with less room and smaller text, for tight places.
    pub fn small(mut self) -> Self {
        self.size = Size::Small;
        self
    }

    /// Higher, with more room and larger text, for what should stand out.
    pub fn large(mut self) -> Self {
        self.size = Size::Large;
        self
    }

    /// Sets the width, which a parent then does not shrink.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Takes the free room of a row, or the width of a column. The height stays.
    pub fn grow(mut self) -> Self {
        self.grow = true;
        self
    }
}

impl View for Button {
    fn view(self) -> AnyView {
        let on_press = self.on_press;
        let (theme, plain) = (THEME.get(), self.tone == Tone::Plain);
        let button = pressable_in(theme, "button", self.tone, self.disabled)
            // Faded, as `pressable` leaves it, the label of a coloured button cannot be read.
            .styles(|styles| {
                styles.disabled(|style| {
                    let style = style.opacity(1.).text_color(theme.muted_text.hsla());
                    if plain {
                        style
                    } else {
                        style
                            .bg(theme.surface.hsla())
                            .border_color(theme.border.hsla())
                    }
                })
            })
            .accessibility_label(self.name.clone())
            .on_click(move |_, _, _| on_press.call(()));
        let (height, padding, text_size, icon_size) = match self.size {
            Size::Small => (scaled(24., theme), 8., Some(theme.text_size - 2.), 14.),
            Size::Medium => (control_height(theme), 12., None, 16.),
            Size::Large => (scaled(40., theme), 16., Some(theme.text_size + 2.), 20.),
        };
        let mut button = button.h(px(height)).px(px(padding));
        if let Some(text_size) = text_size {
            button = button.text_size(px(text_size));
        }
        let mut button = match self.icon {
            Some(icon) => button
                .w(px(height))
                .px_0()
                .child(media::svg_icon(icon, None, icon_size)),
            // The button keeps its size, so its text needs no box to wrap in.
            None => {
                let name = SharedString::from(self.name);
                button.child(name.clone().test_text(name))
            }
        };
        if let Some(width) = self.width {
            button = button.w(width.pixels());
        }
        if self.grow {
            button = button.flex_grow(1.);
        }
        let mut frame = fit(button);
        if self.width.is_some() {
            frame = frame.flex_shrink_0();
        }
        if self.grow {
            raw(grown(frame, false))
        } else {
            raw(frame)
        }
    }
}

/// A link that opens `address` in the browser. Only `http`, `https` and `mailto` addresses open: the
/// address is often data from someone else, and any other kind would start a file or a program.
/// For another kind, use [`on_press`](Link::on_press).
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
    /// Runs `f` instead of opening the address. This is the way to open an address of another kind.
    pub fn on_press(mut self, f: impl Fn() + 'static) -> Self {
        self.on_press = Some(Callback::new(move |()| f()));
        self
    }

    /// A disabled control ignores mouse and keyboard and is skipped by Tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Whether a `mailto` query names a file to attach, which some mail clients do.
fn attaches_a_file(address: &str) -> bool {
    let query = address.split_once('?').map_or("", |(_, query)| query);
    query.split('&').any(|field| {
        let name = field.split_once('=').map_or(field, |(name, _)| name);
        let mut bytes = Vec::new();
        let mut rest = name.bytes();
        while let Some(byte) = rest.next() {
            let hex = |digits: &[u8]| {
                std::str::from_utf8(digits)
                    .ok()
                    .and_then(|digits| u8::from_str_radix(digits, 16).ok())
            };
            let decoded = if byte == b'%' {
                let digits = [rest.next(), rest.next()];
                match digits {
                    [Some(high), Some(low)] => hex(&[high, low]),
                    _ => None,
                }
            } else {
                Some(byte)
            };
            bytes.push(decoded.unwrap_or(b'%'));
        }
        bytes.eq_ignore_ascii_case(b"attach") || bytes.eq_ignore_ascii_case(b"attachment")
    })
}

/// Opens `address` if it is a web or mail address, and logs and does nothing for anything else.
fn open(address: &str, cx: &mut App) {
    let address = address.trim();
    let scheme = address.split_once(':').map(|(scheme, _)| scheme);
    let allowed = scheme.is_some_and(|scheme| {
        ["http", "https", "mailto"]
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
    });
    let attaches = scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case("mailto"))
        && attaches_a_file(address);
    if allowed && !attaches {
        cx.open_url(address);
    } else {
        eprintln!(
            "a link to {address:?} was not opened: only http, https and mailto without an attachment open"
        );
    }
}

impl View for Link {
    fn view(self) -> AnyView {
        let Self {
            text,
            address,
            disabled,
            on_press,
        } = self;
        let theme = THEME.get();
        let color = theme.primary.hsla();
        // A line under the text rather than an underline: GPUI cannot add an underline on hover.
        let mut label = visual_text(&text)
            .border_b_1()
            .border_color(transparent_black());
        if !disabled {
            label = label.group_hover("link", move |style| style.border_color(color));
        }
        raw(fit(pressable_in(theme, "link", Tone::Plain, disabled)
            .role(gpui::Role::Link)
            .accessibility_label(text)
            // A link is as big as its text, and has no button look.
            .group("link")
            .h_auto()
            .px_0()
            .border_0()
            .line_height(phi())
            .hover(|style| style)
            .active(|style| style.opacity(0.7))
            .text_color(color)
            .on_click(move |_, _, cx| match &on_press {
                Some(on_press) => on_press.call(()),
                None => open(&address, cx),
            })
            .child(label)))
    }
}
