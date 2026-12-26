//! Tabs.

use super::{
    cover::cover,
    shared::{Tone, native, pressable, use_native, visual_text},
};
use crate::{AnyView, Bind, IntoText, Read, THEME, View, raw, runtime::mount_fn, view::for_tuples};
use gpui::{
    FocusHandle, InteractiveElement, ParentElement, Role, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder, px,
};
use std::{cell::RefCell, rc::Rc};

/// Shows one of several panels. `selected` is the position of the open tab, and `name` says what
/// the tabs are for, for screen readers.
///
/// Tab reaches the open tab. Left, Right, Home and End open another one. A position past the end
/// shows the last tab, and leaves `selected` as it is. A panel starts again each time it is opened,
/// so keep what must last outside of it.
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
        native(move |_, cx| {
            let theme = THEME.get();
            let count = self.tabs.len();
            let open = self.selected.get().min(count.saturating_sub(1));

            // One handle per tab, so that the arrow keys can move the focus.
            let handles = use_native(Rc::<RefCell<Vec<FocusHandle>>>::default);
            handles
                .borrow_mut()
                .resize_with(count, || cx.focus_handle());
            let handles = handles.borrow().clone();

            let mut open_tab = None;
            let mut buttons = Vec::new();
            for (index, tab) in self.tabs.into_iter().enumerate() {
                let selected = self.selected.clone();
                let color = if index == open {
                    theme.text
                } else {
                    theme.muted_text
                };
                let line = if index == open {
                    theme.primary.hsla()
                } else {
                    gpui::transparent_black()
                };
                buttons.push(cover(
                    pressable(index, Tone::Plain, self.disabled)
                        .rounded(px(0.))
                        // Only a line below, above the line under the whole bar.
                        .border_0()
                        .border_b_2()
                        .border_color(line)
                        .text_color(color.hsla())
                        .track_focus(&handles[index])
                        .tab_stop(index == open)
                        .role(Role::Tab)
                        .aria_selected(index == open)
                        .aria_position_in_set(index)
                        .aria_size_of_set(count)
                        .accessibility_label(tab.text.clone())
                        .on_click(move |_, _, _| selected.set(index))
                        .child(visual_text(&tab.text)),
                ));
                if index == open {
                    open_tab = Some((tab.text, tab.panel));
                }
            }

            let selected = self.selected;
            let bar = div()
                .id("tabs")
                .role(Role::TabList)
                .aria_label(self.name)
                .flex()
                .gap(px(4.))
                .border_b_1()
                .border_color(theme.border.hsla())
                .when(!self.disabled, |bar| {
                    bar.on_key_down(move |event, window, cx| {
                        let focused = handles.iter().position(|tab| tab.is_focused(window));
                        let Some(current) = focused else { return };
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let next = match event.keystroke.key.as_str() {
                            "left" => (current + count - 1) % count,
                            "right" => (current + 1) % count,
                            "home" => 0,
                            "end" => count - 1,
                            _ => return,
                        };
                        selected.set(next);
                        window.focus(&handles[next], cx);
                        cx.stop_propagation();
                    })
                })
                .children(buttons);

            // The id gives each panel its own state.
            let panel = open_tab.map(|(text, panel)| {
                div()
                    .id(("panel", open))
                    .role(Role::TabPanel)
                    .aria_label(text)
                    .child(mount_fn(move |_, _| panel()).0)
            });
            raw(div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(bar)
                .children(panel))
        })
    }
}
