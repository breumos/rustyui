//! Buttons and links.

use super::{
    cover::Shrink,
    face::{Face, Own},
    media,
    shared::{Extent, Ring, control_height, scaled, visual_text},
    tone::{Palette, Tone},
};
use crate::{
    AnyView, Callback, IntoText, Length, Read, THEME, View, icons,
    mount::placed,
    raw,
    style::states::{More, control_states},
};
use gpui::{
    App, ClickEvent, InteractiveElement, Role, SharedString, Styled, Window, phi, px,
    transparent_black,
};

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
    size: ButtonSize,
    extent: Extent,
    states: Option<Box<More>>,
}

#[derive(Clone, Copy)]
enum ButtonSize {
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
            size: ButtonSize::Medium,
            extent: Extent::default(),
            states: None,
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
        self.size = ButtonSize::Small;
        self
    }

    /// For what should stand out: 40 pixels high, with more room, larger text and a larger icon.
    /// A theme text size above 14 makes it higher.
    pub fn large(mut self) -> Self {
        self.size = ButtonSize::Large;
        self
    }

    /// Sets the width. A parent does not shrink it, unless it is a part of the parent, as in
    /// `.width(percent(50))`.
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
        let (theme, disabled) = (&THEME.get(), self.disabled);
        let (height, padding, text_size, icon_size) = match self.size {
            ButtonSize::Small => (scaled(24., *theme), 8., Some(theme.text_size - 2.), 14.),
            ButtonSize::Medium => (control_height(*theme), 12., None, 16.),
            ButtonSize::Large => (scaled(40., *theme), 16., Some(theme.text_size + 2.), 20.),
        };
        let name = SharedString::from(self.name);
        let ring = Ring::new(theme);
        let mut face = Face::new("button", Role::Button, name.clone(), disabled, ring);
        let look = Palette::new(theme, self.tone);
        look.dress(face.parts(), theme, disabled);
        face.looks(self.states);
        face.point(&look);
        let mut it = face.parts().h(px(height)).px(px(padding));
        if disabled {
            // Faded, as `dress` leaves it, the label of a coloured button cannot be read.
            it = it.opacity(1.).text_color(theme.muted_text.hsla());
            if self.tone != Tone::Plain {
                it = it
                    .bg(theme.surface.hsla())
                    .border_color(theme.border.hsla());
            }
        }
        if let Some(text_size) = text_size {
            it = it.text_size(px(text_size));
        }
        let sized = extent.width.is_some() || extent.grow;
        it = match self.icon {
            Some(_) => it.w(px(height)).px_0(),
            // A button of a set size can be narrower than its label, which then wraps and makes
            // the button taller.
            None if sized => it
                .h_auto()
                .min_h(px(height))
                .py(px(4.))
                .overflow_hidden()
                .text_center(),
            // Any other is as wide as its label, which then never wraps.
            None => it.whitespace_nowrap(),
        };
        if let Some(width) = extent.width {
            it = it.w(width.inside());
        }
        if extent.grow {
            it.flex_grow(1.).flex_shrink(1.).min_w_0();
        }
        let on_click = move |_: &ClickEvent, _: &mut Window, _: &mut App| on_press.call(());
        let button = match self.icon {
            Some(icon) => face.build(on_click, media::svg_icon(icon, None, icon_size)),
            None => face.with_label(on_click, name),
        };
        let button = Shrink::new(placed(button));
        if sized {
            raw(extent.apply(button))
        } else {
            placed(button)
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
        states: None,
    }
}

/// Made with [`link`].
#[must_use = "a link is only drawn when it is returned or placed inside another widget"]
pub struct Link {
    text: String,
    address: String,
    disabled: bool,
    on_press: Option<Callback>,
    states: Option<Box<More>>,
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

control_states!(Button);
control_states!(Link);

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
            states,
        } = self;
        let theme = &THEME.get();
        let color = theme.primary.hsla();
        // A line under the text rather than an underline: GPUI cannot add an underline on hover.
        let mut label = visual_text(&text)
            .border_b_1()
            .border_color(transparent_black());
        if !disabled {
            label = label.group_hover("link", move |style| style.border_color(color));
        }
        // A link is as big as its text, and has no button look.
        let (name, ring) = (text.into(), Ring::new(theme));
        let mut face = Face::new("link", Role::Link, name, disabled, ring);
        Palette::new(theme, Tone::Plain).dress(face.parts(), theme, disabled);
        face.parts()
            .h_auto()
            .px_0()
            .border_0()
            .line_height(phi())
            .text_color(color);
        face.group("link");
        face.looks(states);
        face.own(Own {
            fade: Some(0.7),
            ..Own::default()
        });
        let on_click = move |_: &ClickEvent, _: &mut Window, cx: &mut App| match &on_press {
            Some(on_press) => on_press.call(()),
            None => open(&address, cx),
        };
        placed(Shrink::new(placed(face.build(on_click, label))))
    }
}
