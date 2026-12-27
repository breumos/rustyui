//! What the three implementations share: the probes, the record of what was rendered, and the
//! constants of the screen.

use gpui::{
    App, AsyncApp, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, Position, SharedString, Style, Window, px,
};
use std::{
    cell::{Cell, RefCell},
    panic::Location,
    time::Instant,
};

pub const WIDTH: f32 = 1200.;
pub const HEIGHT: f32 = 800.;
pub const ROW: f32 = 40.;
pub const MAX_ITEMS: usize = 10_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    RustyUi,
    Raw,
    Cached,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::RustyUi => "rustyui",
            Kind::Raw => "gpui_raw",
            Kind::Cached => "gpui_cached",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Setup {
    pub kind: Kind,
    /// Items on the screen, or in the virtual list.
    pub n: usize,
    /// A virtual list instead of a scroll area.
    pub virtual_list: bool,
    /// Whether to run the scenarios, or only to show the screen.
    pub drive: bool,
}

/// What the app code saw while the current drawing ran. It proves that a sample changed the screen.
#[derive(Default)]
pub struct Seen {
    pub draw: u64,
    /// For each item: the drawing that last rendered it, and the number it showed.
    pub items: Vec<(u64, i64)>,
    pub item_renders: usize,
    pub highest_item: usize,
    pub header: (u64, u32),
    /// How many items the root had when it last rendered.
    pub listed: usize,
    /// Times of this drawing: the end of request_layout and the start of paint.
    pub laid_out: Option<Instant>,
    pub painting: Option<Instant>,
    /// Where the content of the scroll area starts and ends.
    pub head_y: f32,
    pub tail_y: f32,
}

thread_local! {
    static SEEN: RefCell<Seen> = RefCell::default();
    static SETUP: Cell<Option<Setup>> = const { Cell::new(None) };
    static STARTED: Cell<bool> = const { Cell::new(false) };
}

pub fn set_setup(setup: Setup) {
    SETUP.set(Some(setup));
    seen(|seen| seen.items = vec![(0, 0); MAX_ITEMS]);
}

pub fn setup() -> Setup {
    SETUP.get().expect("set in main")
}

pub fn seen<R>(f: impl FnOnce(&mut Seen) -> R) -> R {
    SEEN.with_borrow_mut(f)
}

pub fn item_rendered(id: usize, value: i64) {
    seen(|seen| {
        seen.items[id] = (seen.draw, value);
        seen.item_renders += 1;
        seen.highest_item = seen.highest_item.max(id);
    });
}

pub fn header_rendered(value: u32, listed: usize) {
    seen(|seen| {
        seen.header = (seen.draw, value);
        seen.listed = listed;
    });
}

/// The same choice as RustyUI makes for its font on Linux.
pub fn ui_font(cx: &App) -> SharedString {
    const COMMON: [&str; 7] = [
        "Adwaita Sans",
        "Cantarell",
        "Ubuntu",
        "Inter",
        "Noto Sans",
        "Liberation Sans",
        "DejaVu Sans",
    ];
    let installed = cx.text_system().all_font_names();
    let font = COMMON
        .iter()
        .find(|font| installed.iter().any(|name| name == *font))
        .expect("a common font is installed");
    SharedString::new_static(font)
}

/// An element of no size that notes when or where it is visited. Both sides place the same ones.
#[derive(Clone, Copy, PartialEq)]
pub enum Probe {
    /// The first child of the screen: the first to be painted.
    First,
    /// The last child of the screen: the last to be laid out. Also starts the scenarios.
    Last,
    /// Around the content of the scroll area.
    Head,
    Tail,
}

impl Element for Probe {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = px(0.).into();
        style.size.height = px(0.).into();
        if matches!(self, Probe::First | Probe::Last) {
            style.position = Position::Absolute;
        }
        let id = window.request_layout(style, [], cx);
        if *self == Probe::Last {
            seen(|seen| seen.laid_out = Some(Instant::now()));
        }
        (id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let y = f32::from(bounds.origin.y);
        match self {
            Probe::Head => seen(|seen| seen.head_y = y),
            Probe::Tail => seen(|seen| seen.tail_y = y),
            Probe::Last if setup().drive && !STARTED.replace(true) => {
                let window_handle = window.window_handle();
                cx.spawn(async move |cx: &mut AsyncApp| {
                    crate::driver::run(window_handle, cx).await;
                })
                .detach();
            }
            _ => {}
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
        if *self == Probe::First {
            seen(|seen| seen.painting = Some(Instant::now()));
        }
    }
}
