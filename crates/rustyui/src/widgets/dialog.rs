//! Dialogs.

use super::shared::{Roomy, native, panel, use_native};
use crate::{AnyView, Bind, Children, IntoChildren, IntoText, Style, View, heading2, raw};
use gpui::{
    AnyWindowHandle, App, AsyncApp, FocusHandle, Global, InteractiveElement, KeyBinding,
    MouseButton, NoAction, ParentElement, ScrollHandle, StatefulInteractiveElement, Styled, Window,
    div, px,
};
use gpui_base::{Scrollbar, ScrollbarAxis};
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
            let content = panel()
                .id("dialog-panel")
                .key_context(PANEL_CONTEXT)
                // Keeps presses on the panel away from the backdrop behind it.
                .occlude()
                .w(px(400.))
                .max_w(viewport.width - edge)
                .max_h(viewport.height - edge)
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(body);
            // Scrolls to a control that the keyboard moves to.
            let content = Scrollbar::bind_scroll_parent(
                content,
                Rc::new(Roomy(scroll)),
                ScrollbarAxis::Vertical,
            );
            let pressed = focus.clone();
            // It occludes, so nothing behind the dialog can be clicked, hovered or scrolled.
            let backdrop = div()
                .size_full()
                .occlude()
                .bg(gpui::black().opacity(0.5))
                .on_any_mouse_down(move |event, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    if event.button == MouseButton::Left && is_top(&pressed, cx) {
                        open.set(false);
                    }
                });
            raw(gpui_base::Dialog::new(cx)
                .focus_handle(focus)
                .stacked_layer(0, layer, top)
                .accessibility_label(self.title)
                // Enter is for the control that has the focus, and does not close the dialog.
                .on_ok(|_, _, _| false)
                .on_open_change(move |is_open, _, _, _| closed.set(is_open))
                .backdrop(backdrop)
                .popup(content))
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

/// What has the focus and its neighbours, which only GPUI knows: the focus goes to each and back.
/// Nothing is drawn in between, so nothing hears of it.
fn way_back(window: &mut Window, cx: &mut App) -> Vec<FocusHandle> {
    let Some(current) = window.focused(cx) else {
        return Vec::new();
    };
    let mut back = vec![current.clone()];
    // Before comes first: what is after the last control is the first one.
    for step in [Window::focus_prev, Window::focus_next] {
        step(window, cx);
        back.extend(window.focused(cx));
        window.focus(&current, cx);
    }
    back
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
        let next = back.into_iter().chain(below.clone()).find(|handle| {
            let inside = below
                .as_ref()
                .is_none_or(|below| below.contains(handle, window));
            inside && handle.is_rendered(window)
        });
        match next {
            Some(next) => window.focus(&next, cx),
            None => window.blur(cx),
        }
    });
}

type Run = Box<dyn FnOnce(&mut App)>;

/// Runs a function soon after it is dropped, which for a value kept with `use_native` is when its
/// widget leaves the screen.
pub(super) struct OnDrop {
    run: Option<Run>,
    app: AsyncApp,
}

impl OnDrop {
    pub(super) fn new(cx: &App, run: impl FnOnce(&mut App) + 'static) -> Self {
        Self {
            run: Some(Box::new(run)),
            app: cx.to_async(),
        }
    }
}

impl Drop for OnDrop {
    fn drop(&mut self) {
        if let Some(run) = self.run.take() {
            // Not at once: a drop can happen while the window is being drawn.
            self.app.spawn(async move |cx| cx.update(run)).detach();
        }
    }
}
