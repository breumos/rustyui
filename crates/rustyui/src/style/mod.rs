//! How widgets look. A style is plain data: each method writes a value, and nothing else happens
//! until the widget is drawn.

pub(crate) mod boxes;
pub(crate) mod layout;
pub(crate) mod motion;
pub(crate) mod states;
pub(crate) mod values;
pub(crate) mod words;

use gpui::{StyleRefinement, Styled};

/// Everything that can be set on a widget.
#[derive(Clone, Default)]
#[doc(hidden)]
pub struct StyleData {
    pub(crate) base: StyleRefinement,
    /// What few widgets set. It costs a pointer where it is not used.
    more: Option<Box<More>>,
}

/// What GPUI has no place for in the style of a box.
#[derive(Clone, Default)]
pub(crate) struct More {
    pub(crate) layout: layout::More,
    pub(crate) boxes: boxes::More,
    pub(crate) states: states::More,
}

impl StyleData {
    /// Whether the box stands out of the flow, where it was put with `absolute`.
    pub(crate) fn in_flow(&self) -> bool {
        self.base.position != Some(gpui::Position::Absolute)
    }

    /// What GPUI's style methods write to.
    pub(crate) fn write(&mut self) -> InPlace<'_> {
        InPlace(&mut self.base)
    }

    /// Makes room for what few widgets set. To only read it, use [`rare`](Self::rare).
    pub(crate) fn more(&mut self) -> &mut More {
        self.more.get_or_insert_default()
    }

    pub(crate) fn rare(&self) -> Option<&More> {
        self.more.as_deref()
    }

    /// What few widgets set, to change only where it is already there.
    pub(crate) fn rare_mut(&mut self) -> Option<&mut More> {
        self.more.as_deref_mut()
    }

    /// Adds the values of `later`, which win over the ones that are here.
    pub(crate) fn add(&mut self, later: Self) {
        let grid = self.base.grid_location.clone();
        gpui::Refineable::refine(&mut self.base, &later.base);
        layout::keep_grid(grid, &mut self.base);
        let sides = later.more.as_ref().map(|more| &more.boxes);
        if sides.is_some() || self.more.is_some() {
            self.more().boxes.add(sides, &later.base);
        }
        if let Some(later) = later.more {
            let more = self.more();
            more.layout.add(later.layout);
            more.states.add(later.states);
        }
    }

    /// The [`z_index`](crate::LayoutStyle::z_index) it was given.
    pub(crate) fn index(&self) -> Option<u16> {
        self.rare().and_then(|more| more.layout.z)
    }

    /// Call it when all methods have run, before the widget is laid out: a box that takes the free
    /// space also gives way, down to a least size that was asked for.
    pub(crate) fn settle(&mut self) {
        if self.base.flex_grow.is_some_and(|share| share > 0.) {
            let least = &mut self.base.min_size;
            least.width.get_or_insert(gpui::px(0.).into());
            least.height.get_or_insert(gpui::px(0.).into());
        }
        self.settle_border();
    }

    /// The part of [`settle`](Self::settle) for a widget that finds its own sizes.
    pub(crate) fn settle_border(&mut self) {
        if let Some(more) = &mut self.more {
            more.boxes.settle(&mut self.base);
        }
    }
}

/// Style data that GPUI's style methods write to where it is, instead of moving it at every call.
pub(crate) struct InPlace<'a>(&'a mut StyleRefinement);

impl Styled for InPlace<'_> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0
    }
}

/// Writes to the style of `it`.
pub(crate) fn write<S: Style>(mut it: S, f: impl FnOnce(InPlace<'_>) -> InPlace<'_>) -> S {
    f(it.style_data().write());
    it
}

/// Writes `value` to the style of `it`, or leaves it as it is when there is none.
pub(crate) fn write_some<S: Style, V>(
    it: S,
    value: Option<V>,
    f: impl FnOnce(InPlace<'_>, V) -> InPlace<'_>,
) -> S {
    match value {
        Some(value) => write(it, |it| f(it, value)),
        None => it,
    }
}

/// Styling for layout, text and image widgets, and for a [`Look`]. Numbers are pixels and colours
/// are `0xRRGGBB`.
///
/// The methods stand in [`LayoutStyle`](crate::LayoutStyle), [`BoxStyle`](crate::BoxStyle),
/// [`WordStyle`](crate::WordStyle), [`StateStyle`](crate::StateStyle) and
/// [`MotionStyle`](crate::MotionStyle). Whatever has this trait has those, and the prelude brings
/// them all.
///
/// Where two methods set the same thing, the later call wins: `.padding(16).padding_left(4)` leaves
/// 4 on the left, and `.padding_left(4).padding(16)` leaves 16. There is no margin; `gap` does that.
///
/// A look used in several places is a [`Look`]:
///
/// ```
/// use rustyui::prelude::*;
///
/// fn card() -> Look {
///     look().padding(16).radius(8).border(1, 0xe4e4e7).shadow(Shadow::Small)
/// }
///
/// column(text("Hi")).look(card());
/// ```
pub trait Style: Sized {
    /// The style data of the widget, which every styling method writes to.
    #[doc(hidden)]
    fn style_data(&mut self) -> &mut StyleData;

    /// Adds the values of `look`. As with single methods, the later call wins:
    /// `.look(card()).padding(8)` is a card with a padding of 8.
    fn look(mut self, look: Look) -> Self {
        self.style_data().add(*look.0);
        self
    }

    /// Applies `style` only when `condition` holds:
    /// `.style_if(done, |it| it.strikethrough())`.
    fn style_if(self, condition: bool, style: impl FnOnce(Self) -> Self) -> Self {
        if condition { style(self) } else { self }
    }
}

/// Style values without a widget, made with [`look()`]. It has every [`Style`] method, and
/// [`Style::look`] puts it on a widget.
#[derive(Clone, Default)]
#[must_use = "a look does nothing until it is given to `.look(..)`"]
pub struct Look(Box<StyleData>);

impl Look {
    pub(crate) fn data(&self) -> &StyleData {
        &self.0
    }
}

impl Style for Look {
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.0
    }
}

/// An empty look, to give values to and use on several widgets:
///
/// ```
/// use rustyui::prelude::*;
///
/// fn quiet() -> Look {
///     look().size(12).color(THEME.get().muted_text)
/// }
///
/// row((text("Saved").look(quiet()), text("2 minutes ago").look(quiet()).italic()));
/// ```
pub fn look() -> Look {
    Look::default()
}
