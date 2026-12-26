//! Dialogs.

use super::shared::{native, panel, use_native};
use crate::{AnyView, Bind, Children, IntoChildren, IntoText, View, heading2, raw};
use gpui::{ParentElement, Styled, div, px};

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

impl View for Dialog {
    fn view(self) -> AnyView {
        if !self.open.get() {
            return raw(div());
        }
        native(move |window, cx| {
            // Escape only reaches the dialog while the focus is in it.
            let focus = use_native(|| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                focus
            });
            let open = self.open;
            let content = panel()
                .w(px(400.))
                .p(px(20.))
                .gap(px(12.))
                .child(heading2(self.title.clone()).view().0)
                .children(self.children.into_elements());
            let centered = div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(content);
            raw(gpui_base::Dialog::new(cx)
                .focus_handle(focus)
                .accessibility_label(self.title)
                .on_open_change(move |is_open, _, _, _| open.set(is_open))
                .popup(centered))
        })
    }
}
