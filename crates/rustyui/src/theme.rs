//! The colours of the built-in widgets.

use crate::{Atom, Color, atom};
use gpui::{App, px};
use gpui_base::ThemeAppearance;

/// The theme of the whole app. Setting it restyles every built-in widget:
/// `THEME.set(Theme::dark())`.
pub static THEME: Atom<Theme> = atom(Theme::light);

/// The colours and the corner size of the built-in widgets.
///
/// Change part of a theme with `Theme { primary: 0x0f766e.into(), ..Theme::light() }`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    /// Behind everything.
    pub background: Color,
    /// Behind controls and panels.
    pub surface: Color,
    /// The usual text.
    pub text: Color,
    /// Less important text, such as a placeholder.
    pub muted_text: Color,
    /// Lines around and between things.
    pub border: Color,
    /// The main action, links and what is switched on.
    pub primary: Color,
    /// Text on `primary`.
    pub on_primary: Color,
    /// Actions that destroy something, and errors.
    pub danger: Color,
    /// Text on `danger`.
    pub on_danger: Color,
    /// The ring around the control that has the keyboard.
    pub focus: Color,
    /// How round corners are, in pixels.
    pub radius: f32,
}

impl Theme {
    /// Dark text on white. This is the default.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            background: Color::new(0xffffff),
            surface: Color::new(0xf4f4f5),
            text: Color::new(0x18181b),
            muted_text: Color::new(0x5b5b66),
            border: Color::new(0xd4d4d8),
            primary: Color::new(0x1d4ed8),
            on_primary: Color::new(0xffffff),
            danger: Color::new(0xb91c1c),
            on_danger: Color::new(0xffffff),
            focus: Color::new(0x2563eb),
            radius: 6.,
        }
    }

    /// Light text on near black.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            background: Color::new(0x18181b),
            surface: Color::new(0x27272a),
            text: Color::new(0xf4f4f5),
            muted_text: Color::new(0xb4b4bd),
            border: Color::new(0x52525b),
            primary: Color::new(0x7db0ff),
            on_primary: Color::new(0x0a1a33),
            danger: Color::new(0xfc8b8b),
            on_danger: Color::new(0x330a0a),
            focus: Color::new(0x93c5fd),
            radius: 6.,
        }
    }

    fn is_dark(&self) -> bool {
        self.background.luminance() < self.text.luminance()
    }

    /// Passes the theme to `gpui-base`, which draws text fields, scrollbars and popups.
    pub(crate) fn apply_to_base(&self, cx: &mut App) {
        let base = gpui_base::Theme::global_mut(cx);
        let is_dark = self.is_dark();
        base.appearance = if is_dark {
            ThemeAppearance::Dark
        } else {
            ThemeAppearance::Light
        };

        let colors = &mut base.tokens.colors;
        *colors = if is_dark {
            gpui_base::ColorTokens::dark()
        } else {
            gpui_base::ColorTokens::light()
        };
        colors.background = self.background.hsla();
        colors.foreground = self.text.hsla();
        colors.surface = self.background.hsla();
        colors.surface_foreground = self.text.hsla();
        colors.primary = self.primary.hsla();
        colors.primary_foreground = self.on_primary.hsla();
        colors.secondary = self.surface.hsla();
        colors.secondary_foreground = self.text.hsla();
        colors.muted = self.surface.hsla();
        colors.muted_foreground = self.muted_text.hsla();
        colors.accent = self.surface.hsla();
        colors.accent_foreground = self.text.hsla();
        colors.destructive = self.danger.hsla();
        colors.destructive_foreground = self.on_danger.hsla();
        colors.border = self.border.hsla();
        colors.input = self.border.hsla();
        colors.ring = self.focus.hsla();
        colors.selection = self.primary.hsla().opacity(0.3);

        let radius = &mut base.tokens.radius;
        radius.sm = px(self.radius / 2.);
        radius.md = px(self.radius);
        radius.lg = px(self.radius * 1.5);
        radius.xl = px(self.radius * 2.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Color, b: Color) -> f32 {
        let (a, b) = (a.luminance() + 0.05, b.luminance() + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn text_is_readable_in_both_themes() {
        for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
            for (what, text, behind) in [
                ("text", theme.text, theme.background),
                ("text on a surface", theme.text, theme.surface),
                ("muted text", theme.muted_text, theme.background),
                ("muted text on a surface", theme.muted_text, theme.surface),
                ("a link", theme.primary, theme.background),
                ("an error", theme.danger, theme.background),
                ("text on primary", theme.on_primary, theme.primary),
                ("text on danger", theme.on_danger, theme.danger),
            ] {
                let ratio = contrast(text, behind);
                assert!(ratio >= 4.5, "{what} in the {name} theme: {ratio:.1} to 1");
            }
        }
    }
}
