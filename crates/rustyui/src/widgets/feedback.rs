//! Messages that appear above the page: tooltips and toasts.

use super::shared::{native, panel, use_native, visual_text};
use crate::{
    AnyView, Atom, IntoText, Read, THEME, View, Write, app::tooltip_overlay, atom, raw, sleep,
    spawn,
};
use gpui::{
    AppContext, Bounds, Context, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use gpui_base::{ElementExt, TestSupportExt, TooltipRequest};
use std::{cell::Cell, rc::Rc, time::Duration};

/// A short explanation that appears while the pointer is over `child`.
pub fn tooltip<Kind>(text: impl IntoText<Kind>, child: impl View) -> AnyView {
    let (text, child) = (text.into_text(), child.view().0);
    native(move |_, _| {
        let bounds = use_native(|| Rc::new(Cell::new(Bounds::default())));
        let new_bounds = bounds.clone();
        raw(div()
            .id("tooltip")
            .relative()
            .on_prepaint(move |bounds, _, _| new_bounds.set(bounds))
            .on_hover(move |is_over, window, cx| {
                let text = text.clone();
                let request = TooltipRequest::new(bounds.get(), move |_, cx| {
                    cx.new(|_| TooltipText(text.clone())).into()
                })
                .with_offset(px(6.));
                tooltip_overlay(cx).update(cx, |overlay, cx| {
                    if *is_over {
                        overlay.request_show(request, window, cx);
                    } else {
                        overlay.request_hide(window, cx);
                    }
                });
            })
            .child(child))
    })
}

struct TooltipText(String);

impl Render for TooltipText {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        panel().p(px(6.)).child(visual_text(&self.0))
    }
}

const TOAST_DURATION: Duration = Duration::from_secs(4);

static TOASTS: Atom<Vec<Toast>> = atom(Vec::new);
static NEXT_TOAST: Atom<u64> = atom(|| 0);

#[derive(Clone)]
struct Toast {
    id: u64,
    text: String,
    is_error: bool,
}

/// Shows a message for four seconds: `button("Save").on_press(|| toast("Saved"))`.
pub fn toast<Kind>(text: impl IntoText<Kind>) {
    show_toast(text.into_text(), false);
}

/// Like [`toast`], for something that went wrong.
pub fn toast_error<Kind>(text: impl IntoText<Kind>) {
    show_toast(text.into_text(), true);
}

fn show_toast(text: String, is_error: bool) {
    let id = NEXT_TOAST.get();
    NEXT_TOAST.set(id + 1);
    TOASTS.update(|toasts| toasts.push(Toast { id, text, is_error }));
    spawn(async move {
        sleep(TOAST_DURATION).await;
        TOASTS.update(|toasts| toasts.retain(|toast| toast.id != id));
    });
}

/// The messages of the whole app. The window draws this above the page.
pub(crate) fn toast_layer() -> AnyView {
    let theme = THEME.get();
    let messages = TOASTS.get().into_iter().map(|toast| {
        let message = panel()
            .id(("toast", toast.id))
            .role(gpui::Role::Alert)
            .aria_label(toast.text.clone())
            .test_support()
            .p(px(12.))
            .child(visual_text(&toast.text));
        if toast.is_error {
            message.text_color(theme.danger.hsla())
        } else {
            message
        }
    });
    raw(div()
        .absolute()
        .right(px(16.))
        .bottom(px(16.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(messages))
}
