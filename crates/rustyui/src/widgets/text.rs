//! Text and headings.

use super::cover::{covered_if, covers};
use crate::{AnyView, IntoText, Style, View, raw};
use gpui::{
    App, AvailableSpace, Bounds, Div, Element, ElementId, FontId, FontWeight, GlobalElementId,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, Role,
    SharedString, StatefulInteractiveElement, Styled, TextRun, WhiteSpace, Window, WrappedLine,
    accesskit, div, px, size,
};
use gpui_base::TestTextExt;
use std::panic::Location;

/// A text. Style it with `.size(20)`, `.bold()` and `.color(0x333333)`.
pub fn text<Kind>(text: impl IntoText<Kind>) -> Text {
    Text {
        frame: None,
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
        frame: Some(frame),
        text,
        heading_level: Some(level),
    }
}

/// A text or a heading.
#[must_use = "a text is only drawn when it is returned or placed inside another widget"]
pub struct Text {
    /// The box of a styled text. A text without a style is only its letters.
    frame: Option<Div>,
    text: String,
    heading_level: Option<usize>,
}

impl Style for Text {
    fn map_frame(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.frame = Some(f(self.frame.unwrap_or_else(|| div().min_w_0())));
        self
    }
}

impl View for Text {
    fn view(self) -> AnyView {
        let Self {
            mut frame,
            text,
            heading_level,
        } = self;
        let text = SharedString::from(text);
        // A background shows the whole box. Without one, only the letters show.
        let filled = frame
            .as_mut()
            .is_some_and(|frame| frame.style().background.is_some());
        let letters = Letters {
            text: text.clone(),
            // A heading itself carries the text for screen readers.
            named: heading_level.is_none(),
        };
        let Some(frame) = frame else {
            return raw(letters.test_text(text));
        };
        let frame = frame.child(letters);
        let element = match heading_level {
            Some(level) => frame
                .id("heading")
                .role(Role::Heading)
                .aria_level(level)
                .aria_label(text.clone())
                .test_text(text)
                .into_any_element(),
            None => frame.test_text(text).into_any_element(),
        };
        covered_if(filled, element)
    }
}

/// The letters of a text, as one box that may shrink, where they wrap. A GPUI text alone does not
/// give way in a row, and would need a box around it for that. Only the letters are drawn and
/// covered, also where the box is wider.
///
/// It does not cut a text short for a `truncate` or `line_clamp` around it, which nothing public can
/// set around a text. A built-in widget that does must not use it.
struct Letters {
    text: SharedString,
    /// Whether screen readers find it.
    named: bool,
}

/// What the size of the letters depends on, besides the room for them.
#[derive(Clone, PartialEq)]
struct Shape {
    text: SharedString,
    run: TextRun,
    font: FontId,
    font_size: Pixels,
    line_height: Pixels,
    wraps: bool,
}

/// The lines of a text. Most have only the first.
type Lines = (Option<WrappedLine>, Vec<WrappedLine>);

impl Shape {
    /// The lines, wrapped at `wrap`.
    fn lines(&self, wrap: Option<Pixels>, window: &mut Window) -> Lines {
        let runs = std::slice::from_ref(&self.run);
        let shaped = window
            .text_system()
            .shape_text(self.text.clone(), self.font_size, runs, wrap, None)
            .map_err(|error| eprintln!("a text was not shaped: {error}"))
            .unwrap_or_default();
        let mut shaped = shaped.into_iter();
        (shaped.next(), shaped.collect())
    }

    /// The width of the longest line before any wrapping, and the height of all lines.
    fn extent(&self, lines: &Lines) -> (Pixels, Pixels) {
        let all = lines.0.iter().chain(&lines.1);
        all.fold((px(0.), px(0.)), |(width, height), line| {
            (
                width.max(line.unwrapped_layout.width).ceil(),
                height + line.size(self.line_height).height,
            )
        })
    }
}

/// Where the letters are and their lines, once their box is known.
struct Placed {
    lines: Lines,
    letters: Bounds<Pixels>,
}

impl Element for Letters {
    type RequestLayoutState = Shape;
    type PrepaintState = Placed;

    fn id(&self) -> Option<ElementId> {
        self.named.then(|| "text".into())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<accesskit::Role> {
        self.named.then_some(accesskit::Role::Label)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_value(self.text.to_string());
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Shape) {
        let style = window.text_style();
        let rem = window.rem_size();
        let font_size = style.font_size.to_pixels(rem);
        let line_height = style.line_height.to_pixels(font_size.into(), rem);
        let run = style.to_run(self.text.len());
        let shape = Shape {
            font: window.text_system().resolve_font(&run.font),
            text: self.text.clone(),
            run,
            font_size,
            line_height: window.pixel_snap(line_height),
            wraps: style.white_space == WhiteSpace::Normal,
        };
        let mut frame = gpui::Style::default();
        frame.min_size.width = px(0.).into();
        let measured = shape.clone();
        let layout = window.request_keyed_measured_layout(
            frame,
            shape.clone(),
            move |known, available, window, _| {
                let room = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    _ => None,
                });
                let wrap = room.filter(|_| measured.wraps);
                let (longest, height) = measured.extent(&measured.lines(wrap, window));
                // Where it wraps, it is as wide as the room, not only as its longest line.
                let width = wrap.map_or(longest, |wrap| longest.min(wrap));
                size(known.width.unwrap_or(width), height)
            },
        );
        (layout, shape)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        shape: &mut Shape,
        window: &mut Window,
        _: &mut App,
    ) -> Placed {
        let mut lines = shape.lines(None, window);
        let (mut longest, mut height) = shape.extent(&lines);
        // Rounding to device pixels can make the box up to one of them narrower than measured.
        if shape.wraps && longest > bounds.size.width + px(1. / window.scale_factor()) {
            lines = shape.lines(Some(bounds.size.width), window);
            (longest, height) = shape.extent(&lines);
        }
        let letters = Bounds::new(bounds.origin, size(longest.min(bounds.size.width), height));
        covers(letters, window);
        Placed { lines, letters }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        shape: &mut Shape,
        Placed { lines, letters }: &mut Placed,
        window: &mut Window,
        cx: &mut App,
    ) {
        let align = window.text_style().text_align;
        let (mut origin, height) = (letters.origin, shape.line_height);
        for line in lines.0.iter().chain(&lines.1) {
            let within = Some(*letters);
            line.paint_background(origin, height, align, within, window, cx)
                .and_then(|()| line.paint(origin, height, align, within, window, cx))
                .unwrap_or_else(|error| eprintln!("a text was not drawn: {error}"));
            origin.y += line.size(height).height;
        }
    }
}
