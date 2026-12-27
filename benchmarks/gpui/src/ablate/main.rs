//! `ablate <variant>`: update_one at N=1000 on a ladder from raw GPUI to RustyUI, one thing added per
//! step. `SAMPLES` sets the number of measured samples. Under callgrind, use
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
}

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
        _ => panic!("unknown variant {name}"),
    };
    VARIANT.set(variant);
    common::set_setup(common::Setup {
        kind: common::Kind::Raw,
        n: N,
        virtual_list: false,
        drive: true,
    });
    match variant {
        Variant::RuiText | Variant::RuiRow | Variant::RuiFull => rui::run(),
        _ => raw::run(),
    }
}
