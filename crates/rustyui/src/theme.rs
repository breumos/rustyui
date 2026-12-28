//! The look of the built-in widgets.

use crate::{Atom, Color, atom};
use gpui::{App, px};
use gpui_base::ThemeAppearance;
use std::cell::Cell;

/// The theme of the whole app. Setting it restyles every built-in widget:
/// `THEME.set(Theme::dark())`.
pub static THEME: Atom<Theme> = atom(Theme::light);

/// The colours, the font, the text size and the corner size of the built-in widgets.
///
/// Change part of a theme with `Theme { primary: 0x0f766e.into(), ..Theme::light() }`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme {
    /// Behind everything.
    pub background: Color,
    /// Behind secondary buttons and disabled controls.
    pub surface: Color,
    /// Behind a secondary or plain button under the pointer. Where `text` on it has a contrast
    /// under 4.5 to 1, a tint of `text` takes its place.
    pub surface_hover: Color,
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
    /// What went well. No built-in widget uses it yet: it is for yours.
    pub success: Color,
    /// Text on `success`.
    pub on_success: Color,
    /// What needs care. No built-in widget uses it yet: it is for yours.
    pub warning: Color,
    /// Text on `warning`.
    pub on_warning: Color,
    /// The ring around the control that has the keyboard.
    pub focus: Color,
    /// How round corners are, in pixels.
    pub radius: f32,
    /// The name of the font of the app. An empty name means the system font. On Linux it
    /// means a common font that is installed.
    pub font: &'static str,
    /// The size of the usual text, in pixels. Headings keep their own sizes.
    pub text_size: f32,
}

impl Theme {
    /// Dark text on white. This is the default.
    #[must_use]
    pub const fn light() -> Self {
        Self {
            background: Color::new(0xffffff),
            surface: Color::new(0xf4f4f5),
            surface_hover: Color::new(0xe2e2e4),
            text: Color::new(0x18181b),
            muted_text: Color::new(0x5b5b66),
            border: Color::new(0xd4d4d8),
            primary: Color::new(0x1d4ed8),
            on_primary: Color::new(0xffffff),
            danger: Color::new(0xb91c1c),
            on_danger: Color::new(0xffffff),
            success: Color::new(0x15803d),
            on_success: Color::new(0xffffff),
            warning: Color::new(0xb45309),
            on_warning: Color::new(0xffffff),
            focus: Color::new(0x2563eb),
            radius: 6.,
            font: "",
            text_size: 14.,
        }
    }

    /// Light text on near black.
    #[must_use]
    pub const fn dark() -> Self {
        Self {
            background: Color::new(0x18181b),
            surface: Color::new(0x27272a),
            surface_hover: Color::new(0x37373a),
            text: Color::new(0xf4f4f5),
            muted_text: Color::new(0xb4b4bd),
            border: Color::new(0x52525b),
            primary: Color::new(0x7db0ff),
            on_primary: Color::new(0x0a1a33),
            danger: Color::new(0xfc8b8b),
            on_danger: Color::new(0x330a0a),
            success: Color::new(0x6ee7a0),
            on_success: Color::new(0x06281a),
            warning: Color::new(0xfbbf24),
            on_warning: Color::new(0x2b1a03),
            focus: Color::new(0x93c5fd),
            radius: 6.,
            font: "",
            text_size: 14.,
        }
    }

    /// Whether the text is lighter than what is behind it.
    pub(crate) fn is_dark(&self) -> bool {
        thread_local! {
            /// The last colours, as every colour token of a screen asks for the same ones.
            static LAST: Cell<Option<(Color, Color, bool)>> = const { Cell::new(None) };
        }
        let (background, text) = (self.background, self.text);
        match LAST.get() {
            Some((behind, before, dark)) if (behind, before) == (background, text) => dark,
            _ => {
                let dark = background.luminance() < text.luminance();
                LAST.set(Some((background, text, dark)));
                dark
            }
        }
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

    #[test]
    fn state_colours_and_hovered_text_are_readable_in_both_themes() {
        for (name, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
            for (what, text, behind) in [
                ("text on a hovered surface", theme.text, theme.surface_hover),
                (
                    "muted text on a hovered surface",
                    theme.muted_text,
                    theme.surface_hover,
                ),
                ("success", theme.success, theme.background),
                ("success on a surface", theme.success, theme.surface),
                ("warning", theme.warning, theme.background),
                ("warning on a surface", theme.warning, theme.surface),
                ("text on success", theme.on_success, theme.success),
                ("text on warning", theme.on_warning, theme.warning),
            ] {
                let ratio = contrast(text, behind);
                assert!(ratio >= 4.5, "{what} in the {name} theme: {ratio:.1} to 1");
            }
        }
    }
}
