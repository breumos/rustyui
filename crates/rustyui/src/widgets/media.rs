//! Images, icons and the loading sign.

use super::shared::visual_text;
use crate::{AnyView, Color, IntoText, Length, Style, View, icons, raw};
use gpui::{
    App, Div, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, img, svg,
};
use gpui_base::TestSupportExt;
use std::path::PathBuf;

/// An image from a file. `description` says what it shows, for people who cannot see it.
#[track_caller]
pub fn image<Kind>(src: impl Into<PathBuf>, description: impl IntoText<Kind>) -> Image {
    Image::new(src.into(), Some(description.into_text()))
}

/// An image that adds nothing to the text around it, so screen readers skip it.
#[track_caller]
pub fn decorative_image(src: impl Into<PathBuf>) -> Image {
    Image::new(src.into(), None)
}

/// An [`image`] or a [`decorative_image`].
#[must_use = "an image is only drawn when it is returned or placed inside another widget"]
pub struct Image {
    src: PathBuf,
    description: Option<String>,
    frame: Div,
}

impl Image {
    #[track_caller]
    fn new(src: PathBuf, description: Option<String>) -> Self {
        let address = src.to_string_lossy();
        assert!(
            !address.starts_with("http://") && !address.starts_with("https://"),
            "images from the web are not in the alpha: save \"{address}\" as a file and pass its path"
        );
        Self {
            src,
            description,
            frame: div().flex_none(),
        }
    }
}

impl Style for Image {
    fn map_frame(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.frame = f(self.frame);
        self
    }
}

impl View for Image {
    fn view(self) -> AnyView {
        let frame = self
            .frame
            .overflow_hidden()
            .child(img(self.src).size_full());
        match self.description {
            Some(description) => raw(frame
                .id("image")
                .role(gpui::Role::Image)
                .aria_label(description)
                .test_support()),
            None => raw(frame),
        }
    }
}

/// A built-in icon, such as `"search"`. It has the colour of the text around it, and screen readers
/// skip it: put a text next to it, or use [`icon_button`](crate::icon_button).
///
/// Names: check, x, plus, minus, search, menu, settings, trash, edit, info, warning, sun, moon,
/// `chevron_up`, `chevron_down`, `chevron_left`, `chevron_right`.
#[track_caller]
pub fn icon(name: &str) -> Icon {
    Icon {
        path: icons::path(name),
        size: Length::from(16),
        color: None,
    }
}

/// Made with [`icon`].
#[must_use = "an icon is only drawn when it is returned or placed inside another widget"]
pub struct Icon {
    path: SharedString,
    size: Length,
    color: Option<Color>,
}

impl Icon {
    /// The width and height.
    pub fn size(mut self, size: impl Into<Length>) -> Self {
        self.size = size.into();
        self
    }

    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl View for Icon {
    fn view(self) -> AnyView {
        raw(svg_icon(self.path, self.color, self.size))
    }
}

/// An icon by its asset path, for use inside other built-in widgets.
pub(super) fn svg_icon(
    path: SharedString,
    color: Option<Color>,
    size: impl Into<Length>,
) -> impl IntoElement {
    SvgIcon {
        path,
        color,
        size: size.into().pixels(),
    }
}

#[derive(IntoElement)]
struct SvgIcon {
    path: SharedString,
    color: Option<Color>,
    size: Pixels,
}

impl RenderOnce for SvgIcon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self
            .color
            .map_or_else(|| window.text_style().color, Color::hsla);
        svg()
            .path(self.path)
            .flex_none()
            .size(self.size)
            .text_color(color)
    }
}

/// Shows that something is loading.
pub fn spinner() -> Spinner {
    Spinner {
        label: "Loading".to_string(),
    }
}

/// Made with [`spinner`].
#[must_use = "a spinner is only drawn when it is returned or placed inside another widget"]
pub struct Spinner {
    label: String,
}

impl Spinner {
    /// What is loading, for screen readers. The default is "Loading".
    pub fn label<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.label = text.into_text();
        self
    }
}

impl View for Spinner {
    fn view(self) -> AnyView {
        raw(div()
            .id("spinner")
            .role(gpui::Role::ProgressIndicator)
            .aria_label(self.label.clone())
            .test_support()
            .child(visual_text(&self.label)))
    }
}
