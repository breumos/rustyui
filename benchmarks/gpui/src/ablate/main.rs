//! `ablate <variant>`: update_one at N=1000 on a ladder from raw GPUI to RustyUI, one thing added per
//! step, and a second screen of cards (`raw_cards`, `rui_cards`). `SAMPLES` sets the number of measured samples. Under callgrind, use
//! `--toggle-collect=*counted_draw*` to count only the measured drawings.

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
}

impl Variant {
    pub fn is_rui(self) -> bool {
        matches!(
            self,
            Variant::RuiText | Variant::RuiRow | Variant::RuiFull | Variant::RuiCards
        )
    }

    pub fn is_cards(self) -> bool {
        matches!(self, Variant::RawCards | Variant::RuiCards)
    }

    /// The height of an item in pixels. Both implementations of a screen must come to it.
    pub fn item_height(self) -> f32 {
        if self.is_cards() { CARD_HEIGHT } else { 40. }
    }
}

/// The height of a card, found by running `ablate raw_cards`, which asserts it.
pub const CARD_HEIGHT: f32 = 112.;

thread_local! {
    static VARIANT: std::cell::Cell<Variant> = const { std::cell::Cell::new(Variant::Raw) };
}

pub fn variant() -> Variant {
    VARIANT.get()
}

pub const N: usize = 1000;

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
        _ => panic!("unknown variant {name}"),
    };
    VARIANT.set(variant);
    common::set_setup(common::Setup {
        kind: common::Kind::Raw,
        n: N,
        virtual_list: false,
        drive: true,
    });
    if variant.is_rui() {
        rui::run();
    } else {
        raw::run();
    }
}
