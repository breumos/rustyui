//! Text and headings.

use super::cover::{covered_if, covers};
use crate::{AnyView, IntoText, Style, View, raw};
use gpui::{
    App, AvailableSpace, Bounds, Div, Element, ElementId, FontId, FontWeight, GlobalElementId,
    InspectorElementId, InteractiveElement, LayoutId, ParentElement, Pixels, Role, SharedString,
    StatefulInteractiveElement, Styled, TextAlign, TextRun, TruncateFrom, WhiteSpace, Window,
    WrappedLine, accesskit, div, point, px, size,
};
use gpui_base::TestTextExt;
use std::{
    cell::{Cell, RefCell},
    panic::Location,
    rc::Rc,
};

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
        match heading_level {
            Some(level) => covered_if(
                filled,
                frame
                    .id("heading")
                    .role(Role::Heading)
                    .aria_level(level)
                    .aria_label(text.clone())
                    .test_text(text),
            ),
            None => covered_if(filled, frame.test_text(text)),
        }
    }
}

thread_local! {
    /// Whether the window that is being drawn has a screen reader on.
    static READER: Cell<bool> = const { Cell::new(false) };
}

/// Tells the texts whether a screen reader is on in the window that is being drawn. Call it before
/// any text of the drawing is laid out: a text without a reader has no id and no node. GPUI keeps
/// the answer the same through a drawing, and draws again when a reader turns on.
pub(crate) fn reader_is_on(on: bool) {
    READER.set(on);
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

/// What the size of the letters depends on, besides the room for them, and the lines found for it.
///
/// The key of the layout of a text is a `Rc<Shape>`. GPUI compares each frame's key with the last
/// one, and an equal key hands the lines found last frame over to this one, so a text that did
/// not change is not shaped again.
struct Shape {
    text: SharedString,
    run: TextRun,
    font: FontId,
    font_size: Pixels,
    line_height: Pixels,
    wraps: bool,
    max_lines: Option<usize>,
    /// Where the letters stand in their box. It does not change the lines.
    align: TextAlign,
    found: RefCell<Found>,
}

/// The lines of a text. Most have only the first.
type Lines = (Option<WrappedLine>, Vec<WrappedLine>);

/// The lines of a text at one width, and how big they are.
struct Fitted {
    lines: Lines,
    /// The width of the longest line before any wrapping.
    longest: Pixels,
    /// The height of all lines.
    height: Pixels,
}

/// The lines of a text that does not wrap, and of the last width it wrapped at.
#[derive(Default)]
struct Found {
    open: Option<Rc<Fitted>>,
    closed: Option<(Pixels, Rc<Fitted>)>,
}

impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        let same = self.font_size == other.font_size
            && self.line_height == other.line_height
            && self.wraps == other.wraps
            && self.max_lines == other.max_lines
            && self.font == other.font
            && self.text == other.text
            && self.run == other.run;
        if same {
            // Whichever is empty takes what the other found: GPUI keeps the newer key.
            let (mut mine, mut theirs) = (self.found.borrow_mut(), other.found.borrow_mut());
            if mine.open.is_none() || theirs.open.is_none() {
                std::mem::swap(&mut *mine, &mut *theirs);
            }
        }
        same
    }
}

impl Shape {
    /// The lines unwrapped, found once.
    fn open(&self, window: &mut Window, cx: &App) -> Rc<Fitted> {
        if let Some(open) = &self.found.borrow().open {
            return open.clone();
        }
        let open = Rc::new(self.fit(self.lines(None, window, cx)));
        self.found.borrow_mut().open = Some(open.clone());
        open
    }

    /// The lines wrapped at `wrap`, found again only for another width.
    fn closed(&self, wrap: Pixels, window: &mut Window, cx: &App) -> Rc<Fitted> {
        if let Some((at, closed)) = &self.found.borrow().closed
            && *at == wrap
        {
            return closed.clone();
        }
        let closed = Rc::new(self.fit(self.lines(Some(wrap), window, cx)));
        self.found.borrow_mut().closed = Some((wrap, closed.clone()));
        closed
    }

    /// The lines for a room of `wrap`. Lines that fit in it are the ones that were not wrapped.
    fn within(&self, wrap: Option<Pixels>, window: &mut Window, cx: &App) -> Rc<Fitted> {
        let open = self.open(window, cx);
        match wrap {
            Some(wrap) if open.longest > wrap => self.closed(wrap, window, cx),
            _ => open,
        }
    }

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
        let cut;
        let run = if self.run.len == text.len() {
            &self.run
        } else {
            cut = TextRun {
                len: text.len(),
                ..self.run.clone()
            };
            &cut
        };
        let shaped = window
            .text_system()
            .shape_text(text, self.font_size, std::slice::from_ref(run), wrap, clamp)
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

    /// The lines with the width of the longest before any wrapping, and the height of all.
    fn fit(&self, lines: Lines) -> Fitted {
        let all = lines.0.iter().chain(&lines.1);
        let (longest, height) = all.fold((px(0.), px(0.)), |(width, height), line| {
            (
                width.max(line.unwrapped_layout.width).ceil(),
                height + line.size(self.line_height).height,
            )
        });
        Fitted {
            lines,
            longest,
            height,
        }
    }
}

/// Where the letters are and their lines, once their box is known.
struct Placed {
    fitted: Rc<Fitted>,
    letters: Bounds<Pixels>,
}

impl Element for Letters {
    type RequestLayoutState = Rc<Shape>;
    type PrepaintState = Placed;

    fn id(&self) -> Option<ElementId> {
        (self.read_aloud && READER.get()).then(|| "text".into())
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
    ) -> (LayoutId, Rc<Shape>) {
        let style = window.text_style();
        let rem = window.rem_size();
        let font_size = style.font_size.to_pixels(rem);
        let line_height = style.line_height.to_pixels(font_size.into(), rem);
        let run = style.to_run(self.text.len());
        let shape = Rc::new(Shape {
            font: window.text_system().resolve_font(&run.font),
            text: self.text.clone(),
            run,
            font_size,
            line_height: window.pixel_snap(line_height),
            wraps: style.white_space == WhiteSpace::Normal,
            max_lines: self.max_lines,
            align: style.text_align,
            found: RefCell::default(),
        });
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
                let fitted = measured.within(wrap, window, cx);
                // Where it wraps, it is as wide as the room, not only as its longest line.
                let width = wrap.map_or(fitted.longest, |wrap| fitted.longest.min(wrap));
                size(known.width.unwrap_or(width), fitted.height)
            },
        );
        (layout, shape)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        shape: &mut Rc<Shape>,
        window: &mut Window,
        cx: &mut App,
    ) -> Placed {
        let mut fitted = shape.open(window, cx);
        // Rounding to device pixels can make the box up to one of them narrower than measured.
        if shape.wraps && fitted.longest > bounds.size.width + px(1. / window.scale_factor()) {
            fitted = shape.closed(bounds.size.width, window, cx);
        }
        let width = fitted.longest.min(bounds.size.width);
        let align = shape.align;
        let lined = shape.run.underline.is_some() || shape.run.strikethrough.is_some();
        let (longest, height) = (fitted.longest, fitted.height);
        if lined && align != TextAlign::Left {
            let lines = shape.apart(&fitted.lines, window);
            fitted = Rc::new(Fitted {
                lines,
                longest,
                height,
            });
        }
        let left = match align {
            TextAlign::Left => px(0.),
            TextAlign::Center => (bounds.size.width - width) / 2.,
            TextAlign::Right => bounds.size.width - width,
        };
        let letters = Bounds::new(bounds.origin + point(left, px(0.)), size(width, height));
        covers(letters, window);
        Placed { fitted, letters }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        shape: &mut Rc<Shape>,
        Placed { fitted, letters }: &mut Placed,
        window: &mut Window,
        cx: &mut App,
    ) {
        let align = shape.align;
        // Each line is placed across what it is painted within.
        let within = match align {
            TextAlign::Left => *letters,
            _ => Bounds::new(bounds.origin, size(bounds.size.width, letters.size.height)),
        };
        let (mut origin, height) = (within.origin, shape.line_height);
        let lines = &fitted.lines;
        for line in lines.0.iter().chain(&lines.1) {
            let within = Some(within);
            line.paint_background(origin, height, align, within, window, cx)
                .and_then(|()| line.paint(origin, height, align, within, window, cx))
                .unwrap_or_else(|error| eprintln!("a text was not drawn: {error}"));
            origin.y += line.size(height).height;
        }
    }
}
