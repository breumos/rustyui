//! Tabs.

use super::{
    cover::cover,
    face::{Face, Seat},
    frame::Frame,
    shared::{Ring, native, use_native, visual_text},
    tone::{Palette, Tone},
};
use crate::{
    AnyView, Bind, IntoChildren, IntoText, Read, THEME, View, mount::mount_fn, raw,
    view::for_tuples,
};
use gpui::{
    App, ClickEvent, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    Role, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
    px,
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
    /// A disabled control ignores mouse and keyboard and is skipped by Tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Where a tab stands in its bar.
#[derive(Clone, Copy)]
struct Place {
    index: usize,
    count: usize,
    open: bool,
}

fn tab_button(
    text: &SharedString,
    place: Place,
    handle: FocusHandle,
    selected: Bind<usize>,
    disabled: bool,
) -> impl IntoElement {
    let theme = THEME.get();
    let Place { index, count, open } = place;
    let color = if open { theme.text } else { theme.muted_text };
    let line = if open {
        theme.primary.hsla()
    } else {
        gpui::transparent_black()
    };
    let look = Palette::new(&theme, Tone::Plain);
    let ring = Ring::new(&theme);
    let mut face = Face::new(index, Role::Tab, text.clone(), disabled, ring);
    look.dress(face.parts(), &theme, disabled);
    face.parts()
        .rounded(px(0.))
        // Only a line below, above the line under the whole bar.
        .border_0()
        .border_b_2()
        .border_color(line)
        .text_color(color.hsla());
    face.point(&look);
    face.sit(Seat {
        handle,
        index,
        count,
        open,
    });
    let on_click = move |_: &ClickEvent, _: &mut Window, _: &mut App| selected.set(index);
    face.build(on_click, visual_text(text.clone()))
}

/// The tab that a key moves to from the tab that has the keyboard.
fn arrow_to(event: &KeyDownEvent, tabs: &[FocusHandle], window: &Window) -> Option<usize> {
    let current = tabs.iter().position(|tab| tab.is_focused(window))?;
    if event.keystroke.modifiers.modified() {
        return None;
    }
    let count = tabs.len();
    match event.keystroke.key.as_str() {
        "left" => Some((current + count - 1) % count),
        "right" => Some((current + 1) % count),
        "home" => Some(0),
        "end" => Some(count - 1),
        _ => None,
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
                let place = Place {
                    index,
                    count,
                    open: index == open,
                };
                let text = SharedString::from(tab.text);
                let button = tab_button(
                    &text,
                    place,
                    handles[index].clone(),
                    self.selected.clone(),
                    self.disabled,
                );
                buttons.push(cover(button));
                if index == open {
                    open_tab = Some((text, tab.panel));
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
                        if let Some(next) = arrow_to(event, &handles, window) {
                            selected.set(next);
                            window.focus(&handles[next], cx);
                            cx.stop_propagation();
                        }
                    })
                })
                .children(buttons);

            // The id gives each panel its own state. The box in it keeps the index of the panel.
            let panel = open_tab.map(|(text, panel)| {
                div()
                    .id(("panel", open))
                    .role(Role::TabPanel)
                    .aria_label(text)
                    .child({
                        let panel = mount_fn(move |_, _| panel()).into_children();
                        Frame::new(Box::default(), false, panel)
                    })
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
