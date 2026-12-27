//! Buttons and links.

use super::{
    media,
    shared::{
        Extent, Face, Ring, Tone, control_height, fit, scaled, tone_pointer, tone_style,
        visual_text,
    },
};
use crate::{AnyView, Callback, IntoText, Length, Read, THEME, View, icons, raw};
use gpui::{
    App, ClickEvent, InteractiveElement, Role, SharedString, StyleRefinement, Styled, Window, phi,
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
    extent: Extent,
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
            extent: Extent::default(),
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

    /// For tight places: 24 pixels high, with less room and smaller text. A theme text size above
    /// 14 makes it higher.
    pub fn small(mut self) -> Self {
        self.size = Size::Small;
        self
    }

    /// For what should stand out: 40 pixels high, with more room, larger text and a larger icon.
    /// A theme text size above 14 makes it higher.
    pub fn large(mut self) -> Self {
        self.size = Size::Large;
        self
    }

    /// Sets the width, which a parent then does not shrink.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.extent.width = Some(width.into());
        self
    }

    /// Takes the free room of a row, or the width of a column. The height stays.
    pub fn grow(mut self) -> Self {
        self.extent.grow = true;
        self
    }
}

impl View for Button {
    fn view(self) -> AnyView {
        let (on_press, extent) = (self.on_press, self.extent);
        extent.announce();
        let (theme, plain, disabled) = (THEME.get(), self.tone == Tone::Plain, self.disabled);
        let (height, padding, text_size, icon_size) = match self.size {
            Size::Small => (scaled(24., theme), 8., Some(theme.text_size - 2.), 14.),
            Size::Medium => (control_height(theme), 12., None, 16.),
            Size::Large => (scaled(40., theme), 16., Some(theme.text_size + 2.), 20.),
        };
        let mut style = tone_style(theme, self.tone, disabled);
        if disabled {
            // Faded, as `tone_style` leaves it, the label of a coloured button cannot be read.
            style = style.opacity(1.).text_color(theme.muted_text.hsla());
            if !plain {
                style = style
                    .bg(theme.surface.hsla())
                    .border_color(theme.border.hsla());
            }
        }
        style = style.h(px(height)).px(px(padding));
        if let Some(text_size) = text_size {
            style = style.text_size(px(text_size));
        }
        let name = SharedString::from(self.name);
        let face = |style| {
            let (hover, active) = if disabled {
                (None, None)
            } else {
                let (hover, active) = tone_pointer(theme, self.tone);
                (Some(hover), Some(active))
            };
            Face {
                id: "button".into(),
                role: Role::Button,
                label: name.clone(),
                disabled,
                style,
                hover,
                active,
                focus: Ring::new(theme),
                group: None,
                tab: None,
            }
        };
        let on_click = Some(move |_: &ClickEvent, _: &mut Window, _: &mut App| on_press.call(()));
        let button = match self.icon {
            Some(icon) => face(sized(style.w(px(height)).px_0(), extent))
                .build(on_click, media::svg_icon(icon, None, icon_size)),
            // A button of a set size can be narrower than its label, which then wraps and makes
            // the button taller.
            None if extent.width.is_some() || extent.grow => {
                let style = style
                    .h_auto()
                    .min_h(px(height))
                    .py(px(4.))
                    .overflow_hidden();
                face(sized(style, extent)).build(on_click, visual_text(name.clone()).text_center())
            }
            None => face(sized(style, extent)).build(on_click, name.clone().test_text(name)),
        };
        raw(extent.apply(fit(button)))
    }
}

/// `style` with the width and growth that `extent` asks for.
fn sized(mut style: StyleRefinement, extent: Extent) -> StyleRefinement {
    if let Some(width) = extent.width {
        style = style.w(width.pixels());
    }
    if extent.grow {
        style = style.flex_grow(1.).flex_shrink(1.).min_w_0();
    }
    style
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
        // A link is as big as its text, and has no button look.
        let style = tone_style(theme, Tone::Plain, disabled)
            .h_auto()
            .px_0()
            .border_0()
            .line_height(phi())
            .text_color(color);
        let face = Face {
            id: "link".into(),
            role: Role::Link,
            label: text.into(),
            disabled,
            style,
            hover: None,
            active: Some(StyleRefinement::default().opacity(0.7)),
            focus: Ring::new(theme),
            group: Some("link".into()),
            tab: None,
        };
        let on_click = Some(
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| match &on_press {
                Some(on_press) => on_press.call(()),
                None => open(&address, cx),
            },
        );
        raw(fit(face.build(on_click, label)))
    }
}
