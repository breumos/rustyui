//! Images, icons and the loading sign.

use super::{
    cover::{cover, covered_if},
    layout::{raised, z_index},
    shared::visual_text,
};
use crate::{
    AnyView, Color, FULL, IntoText, Length, Read, Style, THEME, View, icons, raw,
    style::{
        StyleData,
        states::{More, Stated},
    },
};
use gpui::{
    AbsoluteLength, Animation, AnimationExt, App, Bounds, DefiniteLength, Element, ElementId,
    Empty, GlobalElementId, Img, InspectorElementId, InteractiveElement, Interactivity,
    IntoElement, LayoutId, ObjectFit, ParentElement, PathBuilder, Pixels, RenderOnce, Role,
    SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, StyledImage,
    Window, accesskit, canvas, div, img, point, px, svg,
};
use gpui_base::TestSupportExt;
use std::{f32::consts::TAU, panic::Location, path::PathBuf, time::Duration};

/// An image from a file. `description` says what it shows, for people who cannot see it, and
/// shows in its place if the file is missing or cannot be read.
///
/// # Panics
///
/// If `src` is a web address: those are not in the alpha.
#[track_caller]
pub fn image<Kind>(src: impl Into<PathBuf>, description: impl IntoText<Kind>) -> Image {
    Image::new(src.into(), Some(description.into_text()))
}

/// An image that adds nothing to the text around it, so screen readers skip it. Nothing shows
/// if the file is missing or cannot be read.
///
/// # Panics
///
/// If `src` is a web address: those are not in the alpha.
#[track_caller]
pub fn decorative_image(src: impl Into<PathBuf>) -> Image {
    Image::new(src.into(), None)
}

/// An [`image`] or a [`decorative_image`].
#[must_use = "an image is only drawn when it is returned or placed inside another widget"]
pub struct Image {
    src: PathBuf,
    description: Option<String>,
    fit: Option<Fit>,
    style: Box<StyleData>,
}

/// How an [`Image`] fills its box when the box has other proportions than the file.
///
/// ```
/// # use rustyui::prelude::*;
/// image("cover.png", "A cover").width(200).height(100).object_fit(Fit::Cover);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[non_exhaustive]
pub enum Fit {
    /// Fills the box and crops what sticks out, keeping the proportions.
    Cover,
    /// Shows all of it inside the box, keeping the proportions.
    Contain,
    /// Stretches to the box, whatever the proportions.
    #[default]
    Fill,
    /// Like `Contain`, but never larger than the file.
    ScaleDown,
    /// Shows the file at its own size, cropped by the box.
    None,
}

impl Fit {
    fn gpui(self) -> ObjectFit {
        match self {
            Self::Cover => ObjectFit::Cover,
            Self::Contain => ObjectFit::Contain,
            Self::Fill => ObjectFit::Fill,
            Self::ScaleDown => ObjectFit::ScaleDown,
            Self::None => ObjectFit::None,
        }
    }
}

impl Image {
    /// How the file fills the box when `width` and `height` have other proportions than it. Only
    /// images have this.
    ///
    /// ```
    /// # use rustyui::prelude::*;
    /// image("avatar.png", "An avatar").width(48).height(48).object_fit(Fit::Cover);
    /// ```
    pub fn object_fit(mut self, fit: Fit) -> Self {
        self.fit = Some(fit);
        self
    }

    #[track_caller]
    fn new(src: PathBuf, description: Option<String>) -> Self {
        let address = src.to_string_lossy();
        let lower = address.to_ascii_lowercase();
        assert!(
            !lower.starts_with("http://") && !lower.starts_with("https://"),
            "images from the web are not in the alpha: save \"{address}\" as a file and pass its path"
        );
        let mut style = Box::<StyleData>::default();
        style.write().flex_none();
        Self {
            src,
            description,
            fit: None,
            style,
        }
    }
}

impl Style for Image {
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.style
    }
}

impl View for Image {
    fn view(mut self) -> AnyView {
        let description = self.description;
        let shown_instead = description.clone();
        let muted = THEME.get().muted_text.hsla();
        let mut image = img(self.src).with_fallback(move || match &shown_instead {
            Some(text) => visual_text(text).text_color(muted).into_any_element(),
            None => Empty.into_any_element(),
        });
        // The styles go on the image itself: it takes the size of the file, and keeps the
        // proportions when only one side is set. It is drawn over its padding, though, so with
        // padding they go on a box around it.
        self.style.settle();
        let z = z_index(&self.style);
        let states = self.style.rare().map(|it| it.states.clone());
        let style = self.style.base;
        let padding = &style.padding;
        let sides = [padding.top, padding.right, padding.bottom, padding.left];
        let mut frame = None;
        // GPUI paints the border over the image, so a border gets a box around the image as well.
        let widths = &style.border_widths;
        let borders = [widths.top, widths.right, widths.bottom, widths.left]
            .iter()
            .any(Option::is_some);
        if borders || sides.iter().any(Option::is_some) {
            *image.style() = inside_padding(&style);
            frame = Some(style);
        } else {
            *image.style() = style;
        }
        if let Some(fit) = self.fit {
            image = image.object_fit(fit.gpui());
        }
        // The id lets an animated image move.
        let image = image.id("image");
        // The looks that show at times go on the box when there is one, else on the image. An image
        // in a box moves to its new size along with it.
        let (own, for_box) = match frame {
            Some(_) => (states.as_ref().and_then(More::transition), states),
            None => (states, None),
        };
        let image = match description {
            Some(description) => cover(Stated::of(
                Described { description, image }.test_support(),
                own.as_ref(),
            )),
            None => cover(Stated::of(image, own.as_ref())),
        };
        let Some(style) = frame else {
            return raised(raw(image), z);
        };
        let filled = style.background.is_some();
        let mut frame = div();
        *frame.style() = style;
        let frame = Stated::of(frame.flex().child(image), for_box.as_ref());
        raised(covered_if(filled, frame), z)
    }
}

/// The style of an image inside a box that has `frame`'s padding. The width and height set on
/// `frame` include that padding and the border, so the image gets what is left.
fn inside_padding(frame: &StyleRefinement) -> StyleRefinement {
    let pixels = |length: DefiniteLength| match length {
        DefiniteLength::Absolute(length) => Some(length.to_pixels(px(0.))),
        DefiniteLength::Fraction(_) => None,
    };
    let less = |side: Option<gpui::Length>, edges: [Option<DefiniteLength>; 4]| match side {
        Some(gpui::Length::Definite(side)) => {
            let edges = edges.into_iter().flatten().map(pixels);
            let edges = edges.sum::<Option<Pixels>>();
            let inside = pixels(side).zip(edges).map(|(side, edges)| side - edges);
            // What is a part of the parent is only known once the box is, so fill the box.
            Some(inside.map_or(FULL.any(), |inside| inside.max(px(0.)).into()))
        }
        side => side,
    };
    let padding = &frame.padding;
    let mut inside = div().flex_none();
    let style = inside.style();
    let border = |width: Option<AbsoluteLength>| width.map(DefiniteLength::Absolute);
    let widths = &frame.border_widths;
    let across = [
        padding.left,
        padding.right,
        border(widths.left),
        border(widths.right),
    ];
    let down = [
        padding.top,
        padding.bottom,
        border(widths.top),
        border(widths.bottom),
    ];
    for (inner, outer) in [
        (&mut style.size, &frame.size),
        (&mut style.min_size, &frame.min_size),
        (&mut style.max_size, &frame.max_size),
    ] {
        inner.width = less(outer.width, across);
        inner.height = less(outer.height, down);
    }
    if frame.flex_grow.is_some() {
        style.flex_grow = frame.flex_grow;
        style.flex_shrink = Some(1.);
        style.flex_basis = frame.flex_basis;
    }
    style.clone()
}

/// An image with its description. GPUI's `img` cannot report one itself, and a frame around it
/// would change how it is laid out.
struct Described {
    description: String,
    image: Stateful<Img>,
}

impl InteractiveElement for Described {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.image.interactivity()
    }
}

impl Element for Described {
    type RequestLayoutState = <Stateful<Img> as Element>::RequestLayoutState;
    type PrepaintState = <Stateful<Img> as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.image)
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.image.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Image)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_label(self.description.as_str());
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.image.request_layout(id, inspector, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.image
            .prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.image
            .paint(id, inspector, bounds, layout, prepaint, window, cx);
    }
}

macro_rules! name_list {
    ($($name:literal)*) => { concat!("Names:" $(, " `", $name, "`")*, ".") };
}

/// A built-in icon, such as `"search"`. It has the colour of the text around it, and screen readers
/// skip it: put a text next to it, or use [`icon_button`](crate::icon_button).
///
/// # Panics
///
/// If there is no icon of that name. The message lists the names.
///
#[doc = icons::with_names!(name_list)]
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

    /// The colour of the drawing. By default it is that of the text around it.
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl View for Icon {
    fn view(self) -> AnyView {
        raw(cover(svg_icon(self.path, self.color, self.size)))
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
        size: size.into().any(),
    }
}

#[derive(IntoElement)]
struct SvgIcon {
    path: SharedString,
    color: Option<Color>,
    size: gpui::Length,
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
        // GPUI shows a still arc when the system asks for reduced motion, and asks for no more
        // frames once the spinner is gone.
        let turning = div().size_full().with_animation(
            "turn",
            Animation::new(Duration::from_secs(1)).repeat(),
            |frame, turned| frame.child(arc(turned)),
        );
        raw(cover(
            div()
                .id("spinner")
                .role(gpui::Role::ProgressIndicator)
                .aria_label(self.label)
                .test_support()
                .flex_none()
                .size(px(16.))
                .child(turning),
        ))
    }
}

/// Three quarters of a circle in the colour of the text, turned by `turned` full turns.
fn arc(turned: f32) -> impl IntoElement {
    const STEPS: u8 = 24;
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, (), window, _| {
            let center = bounds.center();
            let radius = bounds.size.width / 2. - px(1.);
            let on_circle = |step: u8| {
                let angle = TAU * (turned + 0.75 * f32::from(step) / f32::from(STEPS));
                center + point(radius * angle.cos(), radius * angle.sin())
            };
            let mut path = PathBuilder::stroke(px(2.));
            path.move_to(on_circle(0));
            for step in 1..=STEPS {
                path.line_to(on_circle(step));
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, window.text_style().color);
            }
        },
    )
    .size_full()
}
