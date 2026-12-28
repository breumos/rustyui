//! The colours of controls: tones, the palette of a tone, and the lines and tints around them.

use super::shared::control_height;
use crate::{Color, Read, THEME, Theme};
use gpui::{Hsla, Styled, px, relative};
use std::cell::Cell;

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

impl Tone {
    const ALL: [Self; 4] = [Self::Secondary, Self::Primary, Self::Danger, Self::Plain];
}

/// What is behind a button, if anything, and the colour of its text.
fn colors(theme: Theme, tone: Tone) -> (Option<Color>, Color) {
    match tone {
        Tone::Secondary => (Some(theme.surface), theme.text),
        Tone::Primary => (Some(theme.primary), theme.on_primary),
        Tone::Danger => (Some(theme.danger), theme.on_danger),
        Tone::Plain => (None, theme.text),
    }
}

/// The background of a button with some of its text colour mixed in, which works on light and dark
/// backgrounds.
fn tinted(theme: Theme, tone: Tone, amount: f32) -> Hsla {
    let (background, text) = colors(theme, tone);
    let tint = text.hsla().opacity(amount);
    background.map_or(tint, |color| color.hsla().blend(tint))
}

/// The colours a button of one tone is drawn with.
#[derive(Clone, Copy)]
pub(super) struct Palette {
    background: Option<Hsla>,
    text: Hsla,
    border: Option<Hsla>,
    pub(super) hover: Hsla,
    pub(super) active: Hsla,
}

impl Palette {
    fn of(theme: Theme, tone: Tone) -> Self {
        let (background, text) = colors(theme, tone);
        Self {
            background: background.map(Color::hsla),
            text: text.hsla(),
            border: (tone == Tone::Secondary).then(|| control_border(theme)),
            hover: hovered(theme, tone),
            active: tinted(theme, tone, 0.16),
        }
    }

    /// The colours of `tone`, mixed once for a theme, as every button of a screen asks for them.
    pub(super) fn new(theme: &Theme, tone: Tone) -> Self {
        /// The looks of one theme, in the order of [`Tone`].
        type Palettes = Cell<Option<(Theme, [Palette; 4])>>;
        thread_local! {
            static LAST: Palettes = const { Cell::new(None) };
        }
        let looks = match LAST.get() {
            Some((of, looks)) if of == *theme => looks,
            _ => {
                let looks = Tone::ALL.map(|tone| Self::of(*theme, tone));
                LAST.set(Some((*theme, looks)));
                looks
            }
        };
        looks[tone as usize]
    }

    /// Writes the look and the centring every button has to `it`. Set sizes after it.
    pub(super) fn dress(&self, it: impl Styled, theme: &Theme, disabled: bool) {
        let mut it = it
            .flex()
            .items_center()
            .justify_center()
            .line_height(relative(1.))
            .flex_none()
            .h(px(control_height(*theme)))
            .gap(px(6.))
            .px(px(12.))
            .rounded(px(theme.radius))
            .border_1()
            .border_color(self.border.unwrap_or_else(gpui::transparent_black))
            .text_color(self.text);
        if let Some(background) = self.background {
            it = it.bg(background);
        }
        if disabled {
            it.opacity(0.5).cursor_not_allowed();
        } else {
            it.cursor_pointer();
        }
    }
}

/// The background of a control under the pointer.
fn hovered(theme: Theme, tone: Tone) -> Hsla {
    // A theme made from `Theme::light()` keeps its light `surface_hover`, also behind light text.
    let (text, behind) = (theme.text, theme.surface_hover);
    let readable = text.contrast(behind, theme.background) >= 4.5;
    match tone {
        Tone::Secondary | Tone::Plain if readable => theme.surface_hover.hsla(),
        _ => tinted(theme, tone, 0.08),
    }
}

/// The line around a control, at least 3 to 1 against the background, where `border` alone is for
/// lines that only separate.
pub(super) fn control_border(theme: Theme) -> Hsla {
    theme
        .border
        .hsla()
        .blend(theme.muted_text.hsla().opacity(0.6))
}

/// The backgrounds of a control without its own colour: under the pointer, and while pressed.
pub(super) fn tints() -> (Hsla, Hsla) {
    let theme = THEME.get();
    let surface = theme.surface.hsla();
    (surface, surface.blend(theme.text.hsla().opacity(0.08)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hover_colour_that_hides_the_text_gives_way_to_a_tint() {
        let dark = Theme {
            background: 0x111111.into(),
            surface: 0x222222.into(),
            text: 0xf0f0f0.into(),
            ..Theme::light()
        };
        let tint = dark.text.hsla().opacity(0.08);
        let secondary = hovered(dark, Tone::Secondary);
        assert_eq!(secondary, dark.surface.hsla().blend(tint));
        assert_eq!(hovered(dark, Tone::Plain), tint);
        let light = Theme::light();
        assert_eq!(hovered(light, Tone::Secondary), light.surface_hover.hsla());
    }
}
