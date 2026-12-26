//! The built-in icons. They were drawn for this project and are part of the binary.

use gpui::{AssetSource, SharedString};
use std::borrow::Cow;

macro_rules! icons {
    ($($name:literal)*) => {
        /// Every icon's name and drawing.
        const ICONS: &[(&str, &[u8])] = &[
            $(($name, include_bytes!(concat!("../assets/icons/", $name, ".svg")))),*
        ];
    };
}

/// Calls the macro `then` with the names of all icons.
macro_rules! with_names {
    ($then:ident) => {
        $then! {
            "check" "x" "plus" "minus" "search" "menu" "settings" "trash" "edit" "info" "warning"
            "sun" "moon" "chevron_up" "chevron_down" "chevron_left" "chevron_right"
        }
    };
}
pub(crate) use with_names;

with_names!(icons);

/// The asset path of an icon. Panics, listing the valid names, if there is no such icon.
#[track_caller]
pub(crate) fn path(name: &str) -> SharedString {
    match ICONS.iter().find(|(known, _)| *known == name) {
        Some((known, _)) => SharedString::new_static(known),
        None => {
            let names: Vec<_> = ICONS.iter().map(|(name, _)| *name).collect();
            panic!("there is no icon \"{name}\". Icons: {}", names.join(", "));
        }
    }
}

/// Gives GPUI the drawings by name.
pub(crate) struct IconAssets;

impl AssetSource for IconAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let icon = ICONS.iter().find(|(name, _)| *name == path);
        Ok(icon.map(|(_, drawing)| Cow::Borrowed(*drawing)))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ICONS.iter().map(|(name, _)| (*name).into()).collect())
    }
}
