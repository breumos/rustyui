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
mod mount;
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
    Resource, on_cleanup, sleep, spawn, use_effect, use_memo, use_resource, use_state,
    use_state_with,
};
pub use rustyui_macros::{f, hook, widget};
pub use state::{Atom, Bind, Callback, Derived, Read, State, Write, atom, derived};
pub use style::{Align, Color, Justify, Length, Shadow, Style};
pub use theme::{THEME, Theme};
pub use view::{AnyView, Child, Children, IntoChildren, IntoText, View, each, raw, when};
pub use widgets::{
    button::{Button, Link, button, icon_button, link},
    choice::{RadioGroup, Select, radio_group, select},
    dialog::{Dialog, dialog},
    feedback::{toast, toast_error, tooltip},
    layout::{Divider, Layout, Scroll, column, divider, row, scroll, spacer, stack},
    list::{List, list},
    media::{Icon, Image, Spinner, decorative_image, icon, image, spinner},
    pressable::{Pressable, PressableStyle, pressable},
    tabs::{IntoTabs, Tab, Tabs, tab, tabs},
    text::{Text, heading1, heading2, heading3, heading4, heading5, heading6, text},
    text_field::{TextArea, TextField, text_area, text_field},
    toggle::{Toggle, checkbox, switch},
};

/// Everything an app uses: `use rustyui::prelude::*;`.
pub mod prelude {
    pub use crate::{
        Align, AnyView, Atom, Bind, Callback, Children, Color, Derived, IntoChildren, IntoText,
        Justify, Length, PressableStyle, Read, Resource, Shadow, State, Style, THEME, Text, Theme,
        View, Write, app, atom, button, checkbox, column, decorative_image, derived, dialog,
        divider, each, f, heading1, heading2, heading3, heading4, heading5, heading6, hook, icon,
        icon_button, image, link, list, on_cleanup, pressable, radio_group, raw, row, scroll,
        select, sleep, spacer, spawn, spinner, stack, switch, tab, tabs, text, text_area,
        text_field, toast, toast_error, tooltip, use_effect, use_memo, use_resource, use_state,
        use_state_with, when, widget,
    };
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
