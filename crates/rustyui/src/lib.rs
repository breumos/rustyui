//! Desktop apps in Rust, with an API that feels familiar after React.
//!
//! Everything an app needs is in the [`prelude`]:
//!
//! ```no_run
//! use rustyui::prelude::*;
//!
//! #[widget]
//! fn counter(start: i32) -> impl View {
//!     let count = use_state(start);
//!
//!     column((
//!         text(f!("Count: {count}")),
//!         button("Add").on_press(move || count.update(|n| *n += 1)),
//!     ))
//!     .gap(8)
//! }
//!
//! fn main() {
//!     app("Counter").run(|| counter(0));
//! }
//! ```

#![warn(missing_docs)]

// Lets `#[widget]` name this crate as `::rustyui` in here too.
extern crate self as rustyui;

mod app;
mod effects;
mod hooks;
mod icons;
mod input;
mod mount;
mod order;
mod runtime;
mod state;
mod style;
#[cfg(feature = "testing")]
pub mod testing;
mod theme;
mod view;
mod widgets;

pub use app::{DesktopApp, app};
pub use hooks::{
    Resource, on_cleanup, sleep, spawn, use_effect, use_later, use_memo, use_resource, use_state,
    use_state_with,
};
pub use rustyui_macros::{f, hook, widget};
pub use state::{Atom, Bind, Callback, Derived, Read, State, Write, atom, derived};
pub use style::boxes::{BoxStyle, Cursor, Shadow, Shadows};
pub use style::layout::{Align, Justify, LayoutStyle};
pub use style::motion::{Ease, Keyframes, Motion, MotionStyle, keyframes, motion};
pub use style::states::StateStyle;
pub use style::values::{
    AUTO, BLACK, Background, Color, ColorToken, FULL, Gradient, Length, Number, TRANSPARENT, WHITE,
    color_token, linear_gradient, percent, rem, rgba,
};
pub use style::words::WordStyle;
pub use style::{Look, Style, look};
pub use theme::{THEME, Theme};
pub use view::{AnyView, Child, Children, IntoChildren, IntoText, View, each, raw, when};
pub use widgets::{
    button::{Button, Link, button, icon_button, link},
    choice::{RadioGroup, Select, radio_group, select},
    container::{Container, Size, container},
    dialog::{Dialog, dialog},
    feedback::{toast, toast_error, tooltip},
    grid::{Grid, grid},
    layout::{Divider, Layout, column, divider, row, spacer, stack},
    list::{List, list},
    media::{Fit, Icon, Image, Spinner, decorative_image, icon, image, spinner},
    pressable::{Pressable, pressable},
    scroll::{Scroll, scroll},
    tabs::{IntoTabs, Tab, Tabs, tab, tabs},
    text::{Text, heading1, heading2, heading3, heading4, heading5, heading6, text},
    text_field::{TextArea, TextField, text_area, text_field},
    toggle::{Toggle, checkbox, switch},
};

/// Everything an app uses: `use rustyui::prelude::*;`.
pub mod prelude {
    pub use crate::{
        AnyView, Atom, Bind, Callback, Children, Derived, IntoChildren, IntoText, Read, Resource,
        Size, State, THEME, Text, Theme, View, Write, app, atom, button, checkbox, column,
        container, decorative_image, derived, dialog, divider, each, f, grid, heading1, heading2,
        heading3, heading4, heading5, heading6, hook, icon, icon_button, image, link, list,
        on_cleanup, pressable, radio_group, raw, row, scroll, select, sleep, spacer, spawn,
        spinner, stack, switch, tab, tabs, text, text_area, text_field, toast, toast_error,
        tooltip, use_effect, use_later, use_memo, use_resource, use_state, use_state_with, when,
        widget,
    };

    // Styling, one line for each file of it.
    pub use crate::{
        AUTO, BLACK, Background, Color, ColorToken, FULL, Gradient, Length, TRANSPARENT, WHITE,
        color_token, linear_gradient, percent, rem, rgba,
    };
    pub use crate::{Align, Justify, LayoutStyle as _};
    pub use crate::{BoxStyle as _, Cursor, Fit, Shadow};
    pub use crate::{Ease, Keyframes, MotionStyle as _, keyframes, motion};
    pub use crate::{Look, Style, look};
    pub use crate::{StateStyle as _, WordStyle as _};
}

/// What the macros use. Not for apps.
#[doc(hidden)]
pub mod __private {
    pub use crate::{
        mount::{Widget, mount},
        runtime::{hook_scope, latest},
    };
    pub use gpui::{App, Window};
}

/// Makes each Rust block of the listed pages of the docs site a doctest of this crate.
macro_rules! website_pages {
    ($($module:ident => $page:literal,)*) => {
        #[cfg(doctest)]
        mod website {
            $(
                #[doc = include_str!(concat!("../../../website/content/docs/", $page, ".mdx"))]
                mod $module {}
            )*
        }

        #[cfg(test)]
        const WEBSITE_PAGES: &[&str] = &[$($page),*];
    };
}

website_pages! {
    atoms => "atoms",
    coming_from_react => "coming-from-react",
    custom_hooks => "custom-hooks",
    effects_and_data => "effects-and-data",
    first_app => "first-app",
    how_it_works => "how-it-works",
    index => "index",
    installation => "installation",
    layout => "layout",
    limits => "limits",
    state => "state",
    styling => "styling",
    styling_layout => "styling-layout",
    styling_motion => "styling-motion",
    styling_states => "styling-states",
    testing => "testing",
    text_values => "text-values",
    theme => "theme",
    widgets_buttons => "widgets/buttons",
    widgets_choices => "widgets/choices",
    widgets_fields => "widgets/fields",
    widgets_index => "widgets/index",
    widgets_layout => "widgets/layout",
    widgets_lists => "widgets/lists",
    widgets_media => "widgets/media",
    widgets_overlays => "widgets/overlays",
    widgets_pressable => "widgets/pressable",
    widgets_text => "widgets/text",
    writing_widgets => "writing-widgets",
}

#[cfg(test)]
mod website_tests {
    use std::{fs, path::Path};

    #[test]
    fn no_rust_block_of_the_docs_site_goes_unchecked() {
        let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../website/content/docs");
        let mut folders = vec![docs.clone()];
        let mut found = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|extension| extension == "mdx") {
                    let page = path.strip_prefix(&docs).unwrap().with_extension("");
                    found.push(page.to_str().unwrap().replace('\\', "/"));

                    // Markdown takes what follows a JSX tag for HTML up to the next blank line,
                    // and rustdoc then skips the block without a word.
                    let source = fs::read_to_string(&path).unwrap();
                    let mut above = "";
                    for (number, line) in source.lines().enumerate() {
                        assert!(
                            !line.trim_start().starts_with("```rust") || above.trim().is_empty(),
                            "{}:{}: put a blank line above this block",
                            path.display(),
                            number + 1,
                        );
                        above = line;
                    }
                }
            }
        }
        found.sort();
        assert_eq!(
            found,
            crate::WEBSITE_PAGES,
            "list every page in `website_pages!`, in order"
        );
    }
}
