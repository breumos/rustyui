//! Dialogs.

use super::{
    layout::{Vertical, scroll_with_key},
    shared::{
        OnDrop, click_away, keep_in_view, keep_scroll_keys, native, panel, scroll_bar, use_native,
    },
};
use crate::{
    AnyView, Bind, Children, IntoChildren, IntoText, View, WordStyle,
    app::{Place, way_back},
    heading2, raw,
};
use gpui::{
    AnyWindowHandle, App, FocusHandle, Global, InteractiveElement, IntoElement, KeyBinding,
    MouseButton, NoAction, ParentElement, ScrollHandle, StatefulInteractiveElement, Styled, Window,
    div, px,
};
use gpui_base::ScrollbarAxis;
use std::{cell::RefCell, rc::Rc};

/// A panel over the window, shown while `open` is true. Escape and a press outside set it to false.
///
/// It can be placed anywhere, for example next to the button that opens it.
pub fn dialog<Kind>(
    open: impl Into<Bind<bool>>,
    title: impl IntoText<Kind>,
    children: impl IntoChildren,
) -> Dialog {
    Dialog {
        open: open.into(),
        title: title.into_text(),
        children: children.into_children(),
    }
}

/// Made with [`dialog`].
#[must_use = "a dialog is only drawn when it is returned or placed inside another widget"]
pub struct Dialog {
    open: Bind<bool>,
    title: String,
    children: Children,
}

/// The key context of the panel of a dialog.
const PANEL_CONTEXT: &str = "DialogPanel";

impl View for Dialog {
    fn view(self) -> AnyView {
        native(move |window, cx| {
            let session = use_native(|| Rc::new(RefCell::new(None::<Session>)));
            if !self.open.get() {
                session.take();
                // Out of the layout, so that it takes no gap in a column or row.
                return raw(div().absolute());
            }
            let (focus, scroll) = {
                let mut session = session.borrow_mut();
                let session = session.get_or_insert_with(|| Session::start(window, cx));
                (session.focus.clone(), session.scroll.clone())
            };

            // The focus stays in the dialog on top: it goes to the first child when the dialog
            // opens, and again when the child that had it is removed. Children can only be found
            // once the dialog has been drawn.
            // This can run after the next event. What that one focused is not drawn yet, so it must
            // not be taken for something outside the dialog.
            let (kept, had) = (focus.clone(), window.focused(cx));
            window.defer(cx, move |window, cx| {
                let moved = window.focused(cx) != had;
                if !moved && is_top(&kept, cx) && !kept.contains_focused(window, cx) {
                    window.focus(&kept, cx);
                    window.focus_next(cx);
                    if !kept.contains_focused(window, cx) {
                        window.focus(&kept, cx);
                    }
                }
            });

            let stack = &cx.default_global::<Stack>().0;
            let layer = stack.iter().position(|(open, _)| *open == focus);
            let layer = layer.unwrap_or_default();
            let top = layer + 1 == stack.len();

            let open = self.open.clone();
            let closed = self.open;
            let viewport = window.viewport_size();
            let edge = px(32.);
            let body = div()
                .flex()
                .flex_col()
                .flex_none()
                .p(px(20.))
                .gap(px(12.))
                .child(heading2(self.title.clone()).size(20).view().0)
                .children(self.children.into_elements());
            let area = div()
                .id("dialog-area")
                .flex_auto()
                .min_h_0()
                .overflow_y_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(&scroll)
                .child(Vertical(body.into_any_element()));
            let area = keep_in_view(area, scroll.clone(), ScrollbarAxis::Vertical);
            let content = panel()
                .id("dialog-panel")
                .key_context(PANEL_CONTEXT)
                // Keeps presses on the panel away from the backdrop behind it.
                .occlude()
                .w(px(400.))
                .max_w(viewport.width - edge)
                .max_h(viewport.height - edge)
                .relative()
                .child(area)
                .child(scroll_bar(ScrollbarAxis::Vertical, &scroll));
            let pressed = focus.clone();
            let backdrop = div().size_full().bg(gpui::black().opacity(0.5));
            let backdrop = click_away(backdrop, move |event, _, cx| {
                if event.button == MouseButton::Left && is_top(&pressed, cx) {
                    open.set(false);
                }
            });
            let dialog = gpui_base::Dialog::new(cx)
                .focus_handle(focus)
                .stacked_layer(0, layer, top)
                .accessibility_label(self.title)
                // Enter is for the control that has the focus, and does not close the dialog.
                .on_ok(|_, _, _| false)
                .on_open_change(move |is_open, _, _, _| closed.set(is_open))
                .backdrop(backdrop)
                .popup(content);
            let view = window.current_view();
            let dialog = div()
                .on_key_down(move |event, _, cx| {
                    if scroll_with_key(&scroll, event, false, true) {
                        cx.notify(view);
                    }
                })
                .child(dialog);
            raw(keep_scroll_keys(div().absolute()).child(dialog))
        })
    }
}

/// The open dialogs, the one on top last, each with where the focus goes when it closes: what had
/// it before, or else what came before or after that in the order of Tab.
#[derive(Default)]
struct Stack(Vec<(FocusHandle, Vec<FocusHandle>)>);

impl Global for Stack {}

fn is_top(dialog: &FocusHandle, cx: &App) -> bool {
    let top = cx.try_global::<Stack>().and_then(|stack| stack.0.last());
    top.is_some_and(|(open, _)| open == dialog)
}

/// What a dialog keeps while it is open. Dropping it gives the focus back.
struct Session {
    focus: FocusHandle,
    scroll: ScrollHandle,
    _end: OnDrop,
}

impl Session {
    fn start(window: &mut Window, cx: &mut App) -> Self {
        if !cx.has_global::<Stack>() {
            // Without this, `gpui-base` takes Enter away from the buttons of a dialog.
            cx.bind_keys([KeyBinding::new("enter", NoAction, Some(PANEL_CONTEXT))]);
        }
        let focus = cx.focus_handle();
        // Before comes first: what is after the last control is the first one.
        let back = way_back(window, cx);
        cx.default_global::<Stack>().0.push((focus.clone(), back));
        let (ended, window) = (focus.clone(), window.window_handle());
        Self {
            focus,
            scroll: ScrollHandle::new(),
            _end: OnDrop::new(cx, move |cx| end(&ended, window, cx)),
        }
    }
}

fn end(dialog: &FocusHandle, window: AnyWindowHandle, cx: &mut App) {
    let stack = &mut cx.default_global::<Stack>().0;
    let Some(index) = stack.iter().position(|(open, _)| open == dialog) else {
        return;
    };
    let (_, back) = stack.remove(index);
    // A dialog that is still open above this one gives the focus back in its place.
    if let Some(above) = stack.get_mut(index) {
        above.1 = back;
        return;
    }
    let below = stack.last().map(|(open, _)| open.clone());
    // Fails only when the window is closed, and then there is no focus to give back.
    let _ = window.update(cx, |_, window, cx| {
        let elsewhere = window.focused(cx);
        if elsewhere.is_some_and(|focused| focused.is_rendered(window)) {
            return;
        }
        // It must not leave a dialog that is still open.
        let next = back.iter().find(|handle| {
            let inside = below
                .as_ref()
                .is_none_or(|below| below.contains(handle, window));
            inside && handle.is_rendered(window)
        });
        if let Some(next) = next {
            window.focus(next, cx);
            if back.first() == Some(next) || !takes_text(window) {
                return;
            }
        }
        // What is typed next must not go into a field that nobody chose.
        if let Some(below) = below {
            window.focus(&below, cx);
        } else {
            window.blur(cx);
            // Tab goes on from here.
            cx.set_global(Place(back));
        }
    });
}

/// Whether a field has the focus.
fn takes_text(window: &Window) -> bool {
    let contexts = window.context_stack();
    contexts.iter().any(|context| context.contains("Input"))
}
