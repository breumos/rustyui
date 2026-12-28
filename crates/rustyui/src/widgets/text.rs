//! Text and headings.

use super::{
    cover::covers,
    frame::{paint_in, prepaint_in, resolved},
    layout::{raised, z_index},
};
use crate::{
    AnyView, IntoText, Style, View, WordStyle,
    mount::{Placed, Spot, id_at, placed},
    style::{
        StyleData,
        states::{Looks, Pointed, needs_id},
    },
};
use gpui::{
    AbsoluteLength, App, AvailableSpace, Bounds, DefiniteLength, Edges, Element, ElementId, Empty,
    FontId, GlobalElementId, InspectorElementId, LayoutId, Length, Pixels, Refineable, Role,
    SharedString, TextAlign, TextRun, TextStyle, TruncateFrom, WhiteSpace, Window, WrappedLine,
    accesskit, point, px, size,
};
use gpui_base::TestTextExt;
use std::{
    cell::{Cell, OnceCell, RefCell},
    panic::Location,
    rc::Rc,
};

/// A text. Style it with `.size(20)`, `.bold()` and `.color(0x333333)`.
pub fn text<Kind>(text: impl IntoText<Kind>) -> Text {
    Text {
        style: None,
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
    let heading = Text {
        style: None,
        text,
        heading_level: Some(level),
        max_lines: None,
    };
    heading.size(f32::from(size)).bold()
}

/// A text or a heading.
#[must_use = "a text is only drawn when it is returned or placed inside another widget"]
pub struct Text {
    style: Option<Box<StyleData>>,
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
    fn style_data(&mut self) -> &mut StyleData {
        self.style.get_or_insert_default()
    }
}

impl View for Text {
    fn view(mut self) -> AnyView {
        let mut z = None;
        if let Some(style) = &mut self.style {
            style.settle();
            z = z_index(style);
        }
        let letters = placed(Letters {
            text: self.text.into(),
            style: self.style,
            heading_level: self.heading_level,
            max_lines: self.max_lines,
            spot: None,
            id: OnceCell::new(),
        });
        match z {
            Some(_) => raised(letters, z),
            None => letters,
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

/// The letters of a text in their box, which may shrink, and then they wrap. A GPUI text alone does
/// not give way in a row, has no look, and would need a box around it for both. Only the letters are
/// covered where the box is wider, unless it has a background. Centered and right aligned text
/// stands in the whole box.
///
/// It does not cut a text short for a `truncate` or `line_clamp` around it, which nothing public can
/// set around a text. A built-in widget that does must not use it.
struct Letters {
    text: SharedString,
    style: Option<Box<StyleData>>,
    heading_level: Option<usize>,
    max_lines: Option<usize>,
    spot: Option<Spot>,
    /// Found when it is laid out.
    id: OnceCell<ElementId>,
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
    /// The last width that the layout asked about.
    measured: Option<Pixels>,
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
    fn new(
        text: SharedString,
        style: &TextStyle,
        max_lines: Option<usize>,
        window: &Window,
    ) -> Rc<Self> {
        let rem = window.rem_size();
        let font_size = style.font_size.to_pixels(rem);
        let line_height = style.line_height.to_pixels(font_size.into(), rem);
        let run = style.to_run(text.len());
        // Text that ends with an ellipsis is found like text of one line that is wrapped.
        let truncates = style.text_overflow.is_some();
        Rc::new(Self {
            font: window.text_system().resolve_font(&run.font),
            text,
            run,
            font_size,
            line_height: window.pixel_snap(line_height),
            wraps: truncates || style.white_space == WhiteSpace::Normal,
            max_lines: if truncates { Some(1) } else { max_lines },
            align: style.text_align,
            found: RefCell::default(),
        })
    }

    /// Lays out a box with this text in it.
    fn request_layout(self: &Rc<Self>, frame: gpui::Style, window: &mut Window) -> LayoutId {
        let shape = self.clone();
        window.request_keyed_measured_layout(
            frame,
            self.clone(),
            // The available room is what is inside the padding, also when the size is known.
            move |_, available, window, cx| {
                let wrap = match available.width {
                    AvailableSpace::Definite(width) if shape.wraps => Some(width.max(px(0.))),
                    _ => None,
                };
                let fitted = shape.within(wrap, window, cx);
                if wrap.is_some() {
                    shape.found.borrow_mut().measured = wrap;
                }
                // Where it wraps, it is as wide as the room, not only as its longest line.
                let width = wrap.map_or(fitted.longest, |wrap| fitted.longest.min(wrap));
                size(width, fitted.height)
            },
        )
    }

    /// The lines to draw in a box that has `room` inside. The box is rounded to device pixels, so
    /// they are the ones it was measured with when that is all that differs.
    fn drawn(&self, room: Pixels, window: &mut Window, cx: &App) -> Rc<Fitted> {
        let pixel = px(1. / window.scale_factor());
        let measured = self.found.borrow().measured;
        let near = measured.filter(|measured| (*measured - room).abs() <= pixel);
        let open = self.open(window, cx);
        // GPUI can know the size from an earlier drawing, and then the last question was another.
        if !self.wraps || near.is_none() && open.longest <= room + pixel {
            return open;
        }
        self.within(Some(near.unwrap_or(room)), window, cx)
    }

    /// Places these lines at the top of `within`, a box without its padding and border.
    fn lay(&self, mut fitted: Rc<Fitted>, within: Bounds<Pixels>, window: &mut Window) -> Laid {
        let width = fitted.longest.min(within.size.width);
        let align = self.align;
        let lined = self.run.underline.is_some() || self.run.strikethrough.is_some();
        let (longest, height) = (fitted.longest, fitted.height);
        if lined && align != TextAlign::Left {
            let lines = self.apart(&fitted.lines, window);
            fitted = Rc::new(Fitted {
                lines,
                longest,
                height,
            });
        }
        let left = match align {
            TextAlign::Left => px(0.),
            TextAlign::Center => (within.size.width - width) / 2.,
            TextAlign::Right => within.size.width - width,
        };
        let letters = Bounds::new(within.origin + point(left, px(0.)), size(width, height));
        Laid {
            fitted,
            letters,
            within,
        }
    }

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

/// The text of a control, in the middle of the box of the control itself, so it is not a box of its
/// own. The control says it to screen readers.
pub(super) struct Label {
    text: SharedString,
    laid: Option<(Rc<Shape>, Option<Laid>)>,
}

impl Label {
    pub(super) fn new(text: SharedString) -> Self {
        Self { text, laid: None }
    }

    /// Lays out the box of the control, which has the text style of what is around it.
    pub(super) fn request_layout(&mut self, frame: gpui::Style, window: &mut Window) -> LayoutId {
        let mut style = window.text_style();
        style.refine(&frame.text);
        let shape = Shape::new(self.text.clone(), &style, None, window);
        let layout = shape.request_layout(frame, window);
        self.laid = Some((shape, None));
        layout
    }

    /// `bounds` is the control, and `style` its look.
    pub(super) fn prepaint(
        &mut self,
        bounds: Bounds<Pixels>,
        style: &gpui::Style,
        window: &mut Window,
        cx: &App,
    ) {
        let Some((shape, laid)) = &mut self.laid else {
            return;
        };
        let room = inside(bounds, &style.padding, &style.border_widths, window);
        let fitted = shape.drawn(room.size.width, window, cx);
        // Where a box around the letters would be, on whole pixels.
        let own = size(fitted.longest.min(room.size.width), fitted.height);
        let left = window.pixel_snap((room.size.width - own.width) / 2.);
        let top = window.pixel_snap((room.size.height - own.height) / 2.);
        let within = Bounds::new(room.origin + point(left, top), own);
        *laid = Some(shape.lay(fitted, within, window));
    }

    pub(super) fn paint(&self, window: &mut Window, cx: &mut App) {
        if let Some((shape, Some(laid))) = &self.laid {
            shown(&self.text, laid.within, window, cx);
            laid.paint(shape, window, cx);
        }
    }
}

/// Lets tests find a text by what it says. It does nothing else.
fn shown(text: &SharedString, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let mut shown = Empty.test_text(text.clone());
    shown.paint(None, None, bounds, &mut (), &mut (), window, cx);
}

/// Where the letters are and their lines, once their box is known.
struct Laid {
    fitted: Rc<Fitted>,
    letters: Bounds<Pixels>,
    /// The box without its padding and border.
    within: Bounds<Pixels>,
}

/// The part of `bounds` inside the padding and the border, which are not parts of the parent.
fn inside(
    bounds: Bounds<Pixels>,
    padding: &Edges<DefiniteLength>,
    border: &Edges<AbsoluteLength>,
    window: &Window,
) -> Bounds<Pixels> {
    let rem = window.rem_size();
    // As GPUI lays them out: a thin line does not round to nothing.
    let least = 1. / window.scale_factor();
    let edge = |padding: DefiniteLength, border: AbsoluteLength| {
        let padding = padding.to_pixels(bounds.size.width.into(), rem);
        let border = border.to_pixels(rem);
        let line = if border == px(0.) {
            border
        } else {
            window.pixel_snap(border).max(px(least))
        };
        window.pixel_snap(padding) + line
    };
    let (left, top) = (
        edge(padding.left, border.left),
        edge(padding.top, border.top),
    );
    let (right, bottom) = (
        edge(padding.right, border.right),
        edge(padding.bottom, border.bottom),
    );
    let room = size(
        (bounds.size.width - left - right).max(px(0.)),
        (bounds.size.height - top - bottom).max(px(0.)),
    );
    Bounds::new(bounds.origin + point(left, top), room)
}

impl Placed for Letters {
    fn place(&mut self, spot: Spot) {
        self.spot = Some(spot);
    }
}

impl Element for Letters {
    /// Also the box of the letters, where only the layout knows how big the padding is.
    // The layout of the letters is boxed: it is only found for padding in percent, and a state of
    // one word less is moved in the registers instead of by a call.
    type RequestLayoutState = (Rc<Shape>, Option<Box<LayoutId>>, Looks);
    type PrepaintState = (Laid, Pointed);

    fn id(&self) -> Option<ElementId> {
        let watched = needs_id(
            self.style
                .as_ref()
                .and_then(|it| it.rare())
                .map(|it| &it.states),
        );
        let name = match self.heading_level {
            Some(_) => "heading",
            None if READER.get() || watched => "text",
            None => return None,
        };
        let id = self.id.get_or_init(|| match self.spot {
            Some(spot) => id_at(spot, &name),
            None => name.into(),
        });
        Some(id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(match self.heading_level {
            Some(_) => Role::Heading,
            None => Role::Label,
        })
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        let text = self.text.to_string();
        match self.heading_level {
            Some(level) => {
                node.set_label(text);
                node.set_level(level);
            }
            None => node.set_value(text),
        }
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = window.text_style();
        let mut frame = gpui::Style::default();
        let mut looks = Looks::default();
        if let Some(own) = &self.style {
            looks = Looks::of(
                &own.base,
                own.rare().map(|it| &it.states),
                id,
                false,
                window,
            );
            let own = looks.style(&own.base);
            style.refine(&own.text);
            frame = resolved(own, self.spot);
        } else if self.spot.is_some_and(|spot| spot.item.is_some()) {
            frame.flex_shrink = 0.;
        }
        let shape = Shape::new(self.text.clone(), &style, self.max_lines, window);
        // Text that wraps or ends with an ellipsis gives way to the others in a row. Text that
        // stays on its line keeps its width.
        if shape.wraps && frame.min_size.width == Length::Auto {
            frame.min_size.width = px(0.).into();
        }
        let sides = &frame.padding;
        let sides = [sides.top, sides.right, sides.bottom, sides.left];
        let of_parent = |side: &DefiniteLength| matches!(side, DefiniteLength::Fraction(_));
        if sides.iter().any(of_parent) {
            let letters = shape.request_layout(gpui::Style::default(), window);
            let layout = window.request_layout(frame, [letters], cx);
            return (layout, (shape, Some(Box::new(letters)), looks));
        }
        (shape.request_layout(frame, window), (shape, None, looks))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (shape, letters, looks): &mut (Rc<Shape>, Option<Box<LayoutId>>, Looks),
        window: &mut Window,
        cx: &mut App,
    ) -> (Laid, Pointed) {
        let Some(style) = &self.style else {
            let fitted = shape.drawn(bounds.size.width, window, cx);
            let laid = shape.lay(fitted, bounds, window);
            covers(laid.letters, window);
            return (laid, Pointed::default());
        };
        let own = looks.style(&style.base);
        let within = if let Some(letters) = letters.as_deref() {
            window.layout_bounds(*letters)
        } else {
            let (mut padding, mut border) = (Edges::default(), Edges::default());
            padding.refine(&own.padding);
            border.refine(&own.border_widths);
            inside(bounds, &padding, &border, window)
        };
        let fitted = shape.drawn(within.size.width, window, cx);
        let laid = shape.lay(fitted, within, window);
        // A background shows the whole box. Without one, only the letters show.
        let filled = own.background.is_some();
        covers(if filled { bounds } else { laid.letters }, window);
        let (pointed, ()) = prepaint_in(style, own, bounds, window, cx, |_, _| ());
        (laid, pointed)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (shape, _, looks): &mut Self::RequestLayoutState,
        (laid, pointed): &mut (Laid, Pointed),
        window: &mut Window,
        cx: &mut App,
    ) {
        shown(&self.text, bounds, window, cx);
        match &self.style {
            Some(style) => {
                looks.follow(pointed, window, cx);
                let applied = looks.style(&style.base);
                paint_in(
                    style,
                    applied,
                    bounds,
                    pointed.hitbox(),
                    window,
                    cx,
                    |window, cx| {
                        laid.paint(shape, window, cx);
                    },
                );
            }
            None => laid.paint(shape, window, cx),
        }
    }
}

impl Laid {
    fn paint(&self, shape: &Shape, window: &mut Window, cx: &mut App) {
        let align = shape.align;
        // Each line is placed across what it is painted within.
        let within = match align {
            TextAlign::Left => self.letters,
            _ => {
                let across = size(self.within.size.width, self.letters.size.height);
                Bounds::new(self.within.origin, across)
            }
        };
        let (mut origin, height) = (within.origin, shape.line_height);
        let lines = &self.fitted.lines;
        for line in lines.0.iter().chain(&lines.1) {
            let within = Some(within);
            line.paint_background(origin, height, align, within, window, cx)
                .and_then(|()| line.paint(origin, height, align, within, window, cx))
                .unwrap_or_else(|error| eprintln!("a text was not drawn: {error}"));
            origin.y += line.size(height).height;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{prelude::*, testing};
    use gpui::px;
    use gpui_base::test_support;

    fn thirds() -> impl View {
        // In two full lines at some of the widths.
        let label = ["i"; 38].join(" ");
        let third = move || button(label.clone()).grow().on_press(|| ());
        let row_of = move |half: usize| {
            let width = 1000. + half as f32 / 2.;
            row((third(), third(), third())).width(width)
        };
        column(each(0..120, |half| half.to_string(), row_of)).align(Align::Start)
    }

    /// Bug: a text is measured at a width like 336.83 and wrapped again at the 336.5 that the box
    /// is rounded to, and draws a line that nothing made room for.
    #[test]
    fn a_text_draws_the_lines_it_was_measured_with() {
        let mut app = testing::open_sized(thirds, 1100., 9000.);
        let (boxes, texts) = app.context().update(|window, _| {
            let boxes = test_support::snapshots(window);
            (boxes, test_support::texts(window))
        });
        for text in texts {
            let drawn = text.bounds();
            let around = |it: &&test_support::ElementSnapshot| {
                it.label().is_some() && it.bounds().contains(&drawn.center())
            };
            let button = boxes
                .iter()
                .find(around)
                .expect("it is in a button")
                .bounds();
            let room = button.size.height - drawn.size.height;
            assert_eq!(room, px(10.), "{drawn:?} in {button:?}");
        }
    }
}
