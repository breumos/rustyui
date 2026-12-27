//! Text and headings.

use super::cover::{covered_if, covers};
use crate::{AnyView, IntoText, Style, View, raw};
use gpui::{
    App, AvailableSpace, Bounds, Div, Element, ElementId, FontId, FontWeight, GlobalElementId,
    InspectorElementId, InteractiveElement, IntoElement, LayoutId, ParentElement, Pixels, Role,
    SharedString, StatefulInteractiveElement, Styled, TextAlign, TextRun, TruncateFrom, WhiteSpace,
    Window, WrappedLine, accesskit, div, point, px, size,
};
use gpui_base::TestTextExt;
use std::panic::Location;

/// A text. Style it with `.size(20)`, `.bold()` and `.color(0x333333)`.
pub fn text<Kind>(text: impl IntoText<Kind>) -> Text {
    Text {
        frame: None,
        text: text.into_text(),
        heading_level: None,
        max_lines: None,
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
        max_lines: None,
    }
}

/// A text or a heading.
#[must_use = "a text is only drawn when it is returned or placed inside another widget"]
pub struct Text {
    /// The box of a styled text. A text without a style is only its letters.
    frame: Option<Div>,
    text: String,
    heading_level: Option<usize>,
    max_lines: Option<usize>,
}

impl Text {
    /// Shows at most this many lines, and at least one. A longer text ends in an ellipsis; screen
    /// readers still get all of it.
    pub fn max_lines(mut self, lines: usize) -> Self {
        self.max_lines = Some(lines.max(1));
        self
    }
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
            max_lines,
        } = self;
        let text = SharedString::from(text);
        // A background shows the whole box. Without one, only the letters show.
        let filled = frame
            .as_mut()
            .is_some_and(|frame| frame.style().background.is_some());
        let letters = Letters {
            text: text.clone(),
            // A heading itself carries the text for screen readers.
            read_aloud: heading_level.is_none(),
            max_lines,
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
/// covered, also where the box is wider. Centered and right aligned text stands in the whole box.
///
/// It does not cut a text short for a `truncate` or `line_clamp` around it, which nothing public can
/// set around a text. A built-in widget that does must not use it.
struct Letters {
    text: SharedString,
    read_aloud: bool,
    max_lines: Option<usize>,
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
    max_lines: Option<usize>,
}

/// The lines of a text. Most have only the first.
type Lines = (Option<WrappedLine>, Vec<WrappedLine>);

impl Shape {
    /// The lines, wrapped at `wrap`, and no more than `max_lines` of them.
    fn lines(&self, wrap: Option<Pixels>, window: &mut Window, cx: &App) -> Lines {
        let lines = self.shape(self.text.clone(), wrap, None, window);
        let Some(max) = self.max_lines else {
            return lines;
        };
        let all = lines.0.iter().chain(&lines.1);
        if all
            .map(|line| 1 + line.wrap_boundaries().len())
            .sum::<usize>()
            <= max
        {
            return lines;
        }
        self.shape(self.cut(max, wrap, cx), wrap, Some(max), window)
    }

    fn shape(
        &self,
        text: SharedString,
        wrap: Option<Pixels>,
        clamp: Option<usize>,
        window: &mut Window,
    ) -> Lines {
        let mut run = self.run.clone();
        run.len = text.len();
        let runs = std::slice::from_ref(&run);
        let shaped = window
            .text_system()
            .shape_text(text, self.font_size, runs, wrap, clamp)
            .map_err(|error| eprintln!("a text was not shaped: {error}"))
            .unwrap_or_default();
        let mut shaped = shaped.into_iter();
        (shaped.next(), shaped.collect())
    }

    /// Makes each wrapped part a line of its own. GPUI 0.3.0 starts the line under, or through, a
    /// wrapped part of centered or right aligned text at the left edge. The letters are placed
    /// right, so only underlined or struck text needs this.
    fn apart(&self, lines: &Lines, window: &mut Window) -> Lines {
        let mut parts = Vec::new();
        for line in lines.0.iter().chain(&lines.1) {
            let runs = &line.unwrapped_layout.runs;
            let ends = line
                .wrap_boundaries()
                .iter()
                .map(|at| runs[at.run_ix].glyphs[at.glyph_ix].index)
                .chain([line.text.len()]);
            let mut start = 0;
            for end in ends {
                let part = line.text[start..end].trim_end().to_string();
                parts.extend(self.shape(part.into(), None, None, window).0);
                start = end;
            }
        }
        let mut parts = parts.into_iter();
        (parts.next(), parts.collect())
    }

    /// The text that shows in `max` lines, with an ellipsis where it was cut.
    fn cut(&self, max: usize, wrap: Option<Pixels>, cx: &App) -> SharedString {
        let mut text = self.text.clone();
        // The wrapper does not look for line breaks when there is only one line.
        if let Some((end, _)) = text.match_indices('\n').nth(max - 1) {
            let more = if text[end..].trim().is_empty() {
                ""
            } else {
                "…"
            };
            text = format!("{}{more}", &text[..end]).into();
        }
        let Some(wrap) = wrap else {
            return text;
        };
        let mut run = self.run.clone();
        run.len = text.len();
        let mut wrapper = cx
            .text_system()
            .line_wrapper(run.font.clone(), self.font_size);
        let runs = std::slice::from_ref(&run);
        wrapper
            .truncate_wrapped_line(text, wrap, max, "…", runs, TruncateFrom::End)
            .0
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
        self.read_aloud.then(|| "text".into())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<accesskit::Role> {
        self.read_aloud.then_some(accesskit::Role::Label)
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
            max_lines: self.max_lines,
        };
        let mut frame = gpui::Style::default();
        frame.min_size.width = px(0.).into();
        let measured = shape.clone();
        let layout = window.request_keyed_measured_layout(
            frame,
            shape.clone(),
            move |known, available, window, cx| {
                let room = known.width.or(match available.width {
                    AvailableSpace::Definite(width) => Some(width),
                    _ => None,
                });
                let wrap = room.filter(|_| measured.wraps);
                let (longest, height) = measured.extent(&measured.lines(wrap, window, cx));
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
        cx: &mut App,
    ) -> Placed {
        let mut lines = shape.lines(None, window, cx);
        let (mut longest, mut height) = shape.extent(&lines);
        // Rounding to device pixels can make the box up to one of them narrower than measured.
        if shape.wraps && longest > bounds.size.width + px(1. / window.scale_factor()) {
            lines = shape.lines(Some(bounds.size.width), window, cx);
            (longest, height) = shape.extent(&lines);
        }
        let width = longest.min(bounds.size.width);
        let align = window.text_style().text_align;
        let lined = shape.run.underline.is_some() || shape.run.strikethrough.is_some();
        if lined && align != TextAlign::Left {
            lines = shape.apart(&lines, window);
        }
        let left = match align {
            TextAlign::Left => px(0.),
            TextAlign::Center => (bounds.size.width - width) / 2.,
            TextAlign::Right => bounds.size.width - width,
        };
        let letters = Bounds::new(bounds.origin + point(left, px(0.)), size(width, height));
        covers(letters, window);
        Placed { lines, letters }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        shape: &mut Shape,
        Placed { lines, letters }: &mut Placed,
        window: &mut Window,
        cx: &mut App,
    ) {
        let align = window.text_style().text_align;
        // Each line is placed across what it is painted within.
        let within = match align {
            TextAlign::Left => *letters,
            _ => Bounds::new(bounds.origin, size(bounds.size.width, letters.size.height)),
        };
        let (mut origin, height) = (within.origin, shape.line_height);
        for line in lines.0.iter().chain(&lines.1) {
            let within = Some(within);
            line.paint_background(origin, height, align, within, window, cx)
                .and_then(|()| line.paint(origin, height, align, within, window, cx))
                .unwrap_or_else(|error| eprintln!("a text was not drawn: {error}"));
            origin.y += line.size(height).height;
        }
    }
}
