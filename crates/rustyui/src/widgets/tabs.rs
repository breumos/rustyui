//! Tabs.

use super::shared::{Tone, pressable, visual_text};
use crate::{AnyView, Bind, IntoText, View, raw, runtime::mount_fn, view::for_tuples};
use gpui::{InteractiveElement, ParentElement, StatefulInteractiveElement, Styled, div, px};

/// Shows one of several panels. `selected` is the position of the open tab, and `name` says what
/// the tabs are for, for screen readers.
///
/// ```no_run
/// # use rustyui::prelude::*;
/// # fn page(open: State<usize>) -> impl View {
/// tabs("Settings", open, (
///     tab("General", || text("Language")),
///     tab("Privacy", || text("Cookies")),
/// ))
/// # }
/// ```
pub fn tabs<Kind>(
    name: impl IntoText<Kind>,
    selected: impl Into<Bind<usize>>,
    tabs: impl IntoTabs,
) -> Tabs {
    Tabs {
        name: name.into_text(),
        selected: selected.into(),
        tabs: tabs.into_tabs(),
        disabled: false,
    }
}

/// One tab for [`tabs`]. `panel` is only called while the tab is open.
pub fn tab<Kind, V: View>(text: impl IntoText<Kind>, panel: impl Fn() -> V + 'static) -> Tab {
    Tab {
        text: text.into_text(),
        panel: Box::new(move || panel().view()),
    }
}

/// Made with [`tab`].
pub struct Tab {
    text: String,
    panel: Box<dyn Fn() -> AnyView>,
}

/// One tab, up to 12 in parentheses, or a `Vec` of them.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be used as tabs",
    note = "pass tabs in parentheses: tabs(\"Settings\", open, (tab(\"General\", || ...), tab(...)))"
)]
pub trait IntoTabs {
    #[doc(hidden)]
    fn into_tabs(self) -> Vec<Tab>;
}

impl IntoTabs for Tab {
    fn into_tabs(self) -> Vec<Tab> {
        vec![self]
    }
}

impl IntoTabs for Vec<Tab> {
    fn into_tabs(self) -> Vec<Tab> {
        self
    }
}

macro_rules! tuple_into_tabs {
    ($($name:ident)*) => {
        impl<$($name: Into<Tab>),*> IntoTabs for ($($name,)*) {
            #[allow(non_snake_case)]
            fn into_tabs(self) -> Vec<Tab> {
                let ($($name,)*) = self;
                vec![$($name.into()),*]
            }
        }
    };
}
for_tuples!(tuple_into_tabs: A B C D E F G H I J K L);

/// Made with [`tabs`].
#[must_use = "tabs are only drawn when they are returned or placed inside another widget"]
pub struct Tabs {
    name: String,
    selected: Bind<usize>,
    tabs: Vec<Tab>,
    disabled: bool,
}

impl Tabs {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl View for Tabs {
    fn view(self) -> AnyView {
        let open = self.selected.get();
        let mut open_panel = None;
        let mut buttons = Vec::new();
        for (index, tab) in self.tabs.into_iter().enumerate() {
            let selected = self.selected.clone();
            let tone = if index == open {
                Tone::Secondary
            } else {
                Tone::Plain
            };
            buttons.push(
                pressable(index, tone, self.disabled)
                    .role(gpui::Role::Tab)
                    .aria_selected(index == open)
                    .accessibility_label(tab.text.clone())
                    .on_click(move |_, _, _| selected.set(index))
                    .child(visual_text(&tab.text)),
            );
            if index == open {
                open_panel = Some(tab.panel);
            }
        }
        let bar = div()
            .id("tabs")
            .role(gpui::Role::TabList)
            .aria_label(self.name)
            .flex()
            .gap(px(4.))
            .children(buttons);
        // The id gives each panel its own state.
        let panel = div()
            .id(("panel", open))
            .children(open_panel.map(|panel| mount_fn(move |_, _| panel()).0));
        raw(div().flex().flex_col().gap(px(12.)).child(bar).child(panel))
    }
}
