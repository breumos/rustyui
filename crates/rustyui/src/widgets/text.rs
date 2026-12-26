//! Text and headings.

use crate::{AnyView, IntoText, Style, View, raw};
use gpui::{
    Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div, px,
};
use gpui_base::TestTextExt;

/// A text. Style it with `.size(20)`, `.bold()` and `.color(0x333333)`.
pub fn text<Kind>(text: impl IntoText<Kind>) -> Text {
    Text {
        frame: div().min_w_0(),
        text: text.into_text(),
        heading_level: None,
    }
}

macro_rules! headings {
    ($($name:ident $level:literal $size:literal)*) => {$(
        #[doc = concat!("A level ", $level, " heading, ", $size, " pixels and bold.")]
        ///
        /// Screen readers announce the level, so pick it by the outline of the page and change the
        /// look with `.size()`.
        pub fn $name<Kind>(text: impl IntoText<Kind>) -> Text {
            heading($level, $size, text.into_text())
        }
    )*};
}

headings! {
    heading1 1 32
    heading2 2 28
    heading3 3 24
    heading4 4 20
    heading5 5 18
    heading6 6 16
}

fn heading(level: usize, size: u8, text: String) -> Text {
    let frame = div()
        .min_w_0()
        .text_size(px(size.into()))
        .font_weight(FontWeight::BOLD);
    Text {
        frame,
        text,
        heading_level: Some(level),
    }
}

/// A text or a heading.
#[must_use = "a text is only drawn when it is returned or placed inside another widget"]
pub struct Text {
    frame: Div,
    text: String,
    heading_level: Option<usize>,
}

impl Style for Text {
    fn map_frame(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.frame = f(self.frame);
        self
    }
}

impl View for Text {
    fn view(self) -> AnyView {
        let Self {
            frame,
            text,
            heading_level,
        } = self;
        match heading_level {
            // The heading itself carries the text for screen readers.
            Some(level) => raw(frame
                .id("heading")
                .role(gpui::Role::Heading)
                .aria_level(level)
                .aria_label(text.clone())
                .child(text.clone())
                .test_text(text)),
            None => raw(frame
                .child(gpui::Text::new("text".into(), text.clone().into()))
                .test_text(text)),
        }
    }
}
