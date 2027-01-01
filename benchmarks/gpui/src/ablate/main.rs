//! `ablate <variant>`: update_one at N=1000 on a ladder from raw GPUI to RustyUI, one thing added per
//! step. Also a screen of cards (`raw_cards`, `rui_cards`), a long list that scrolls (`raw_list`,
//! `rui_list`) and a form of controls (`rui_controls`). `SAMPLES` sets the number of measured samples.
//! Under callgrind, use `--toggle-collect=*counted_draw*` to count only the measured drawings.

#[allow(dead_code)]
#[path = "../common.rs"]
mod common;
mod driver;
mod raw;
mod rui;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Variant {
    /// Plain GPUI, one entity view per item, a hand-made button.
    Raw,
    /// The button is gpui-base's.
    RawBase,
    /// Plus the boxes (layout nodes) RustyUI puts around rows, texts and buttons.
    RawBoxes,
    /// Plus the element ids, wrappers, accessibility names and button styles RustyUI emits.
    RawNamed,
    /// RustyUI, an item is one text.
    RuiText,
    /// RustyUI, an item is a row of two texts.
    RuiRow,
    /// RustyUI, the whole item.
    RuiFull,
    /// `Raw` plus what RustyUI's button gives the user: keyboard focus by Tab, Enter and Space, a
    /// ring on keyboard focus, disabled handling. An extra reference; `Raw` stays the headline.
    RawEqual,
    /// The second screen: an item is a card, in plain GPUI.
    RawCards,
    /// The second screen: an item is a card, in RustyUI.
    RuiCards,
    /// The third screen: the items of `Raw` in `gpui::list`, which scrolls in every sample.
    RawList,
    /// The third screen: the items of `RuiFull` in RustyUI's `list`.
    RuiList,
    /// The fourth screen: RustyUI's controls. Plain GPUI has none to compare with, so its count is
    /// only compared with the count before a change.
    RuiControls,
}

impl Variant {
    pub fn is_rui(self) -> bool {
        matches!(
            self,
            Variant::RuiText
                | Variant::RuiRow
                | Variant::RuiFull
                | Variant::RuiCards
                | Variant::RuiList
                | Variant::RuiControls
        )
    }

    pub fn is_list(self) -> bool {
        matches!(self, Variant::RawList | Variant::RuiList)
    }

    /// How many items the screen has.
    pub fn n(self) -> usize {
        match self {
            Variant::RawList | Variant::RuiList => common::MAX_ITEMS,
            Variant::RuiControls => 100,
            _ => 1000,
        }
    }

    /// The height of an item in pixels. Both implementations of a screen must come to it.
    pub fn item_height(self) -> f32 {
        match self {
            Variant::RawCards | Variant::RuiCards => CARD_HEIGHT,
            Variant::RuiControls => CONTROLS_HEIGHT,
            _ => common::ROW,
        }
    }
}

/// The height of a card, found by running `ablate raw_cards`, which asserts it.
pub const CARD_HEIGHT: f32 = 112.;
/// The height of an item of the controls, found in the same way.
pub const CONTROLS_HEIGHT: f32 = 91.;

thread_local! {
    static VARIANT: std::cell::Cell<Variant> = const { std::cell::Cell::new(Variant::Raw) };
}

pub fn variant() -> Variant {
    VARIANT.get()
}

/// With `DEPTH` set: prints once how many ids are on the path to an element among the items.
pub struct Depth;

impl gpui::Element for Depth {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        Some("depth".into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> (gpui::LayoutId, ()) {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| eprintln!("path to the items: {}", id.unwrap()));
        (window.request_layout(gpui::Style::default(), [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut (),
        _: &mut gpui::Window,
        _: &mut gpui::App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut gpui::Window,
        _: &mut gpui::App,
    ) {
    }
}

fn main() {
    let name = std::env::args().nth(1).expect("a variant");
    let variant = match name.as_str() {
        "raw" => Variant::Raw,
        "raw_base" => Variant::RawBase,
        "raw_boxes" => Variant::RawBoxes,
        "raw_named" => Variant::RawNamed,
        "rui_text" => Variant::RuiText,
        "rui_row" => Variant::RuiRow,
        "rui_full" => Variant::RuiFull,
        "raw_equal" => Variant::RawEqual,
        "raw_cards" => Variant::RawCards,
        "rui_cards" => Variant::RuiCards,
        "raw_list" => Variant::RawList,
        "rui_list" => Variant::RuiList,
        "rui_controls" => Variant::RuiControls,
        _ => panic!("unknown variant {name}"),
    };
    VARIANT.set(variant);
    common::set_setup(common::Setup {
        kind: common::Kind::Raw,
        n: variant.n(),
        virtual_list: false,
        drive: true,
    });
    if variant.is_rui() {
        rui::run();
    } else {
        raw::run();
    }
}
