//! Messages that appear above the page: tooltips and toasts.

use super::{
    cover::{Covered, measured},
    shared::{Extent, OnDrop, native, panel, use_native, visual_text},
};
use crate::{
    AnyView, Atom, IntoText, Read, THEME, View, Write, app::tooltip_overlay, atom, raw, sleep,
    spawn,
};
use gpui::{
    App, AppContext, Bounds, Context, DispatchPhase, FocusHandle, Global, HitboxBehavior,
    InteractiveElement, IntoElement, MouseDownEvent, MouseExitEvent, MouseMoveEvent, ParentElement,
    Pixels, Render, StatefulInteractiveElement, Styled, WeakFocusHandle, Window, accesskit::Live,
    canvas, deferred, div, px,
};
use gpui_base::{TestSupportExt, TooltipRequest};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

/// A short explanation that appears while the pointer is over `child` or the keyboard is on it.
pub fn tooltip<Kind>(text: impl IntoText<Kind>, child: impl View) -> AnyView {
    let text = text.into_text();
    let (child, extent) = Extent::made(child);
    let child = child.0;
    native(move |window, cx| {
        let (trigger, _listeners) = use_native(|| Trigger::new(window, cx));
        trigger.text.replace(text.clone());
        let covered = Covered::default();
        let pressed = trigger.clone();
        // A grid of one gives the child the size it would have without the tooltip. A child that
        // grows needs a row to grow in.
        let target = div().id("tooltip");
        let target = if extent.grow {
            target.flex()
        } else {
            target.grid()
        };
        let target = target
            // Screen readers cannot be given this on the child's own element.
            .role(gpui::Role::Group)
            .aria_description(text)
            .track_focus(&trigger.focus)
            // The box can be wider than what shows in it. A press beside that is not for it.
            .on_any_mouse_down(move |event, window, _| {
                if !pressed.bounds.get().contains(&event.position) {
                    window.prevent_default();
                }
            })
            .child(measured(child, covered.clone()))
            .child(pointer(trigger, covered));
        raw(extent.pass_to(target))
    })
}

/// Shows and hides the tooltip as the pointer comes over what the child shows, and leaves it.
fn pointer(trigger: Rc<Trigger>, covered: Covered) -> impl IntoElement {
    let measured = trigger.clone();
    canvas(
        // After the child, so that what the child shows is known.
        move |bounds, window, _| {
            let shown = covered.get().unwrap_or(bounds);
            measured.bounds.set(shown);
            window.insert_hitbox(shown, HitboxBehavior::Normal)
        },
        move |_, hitbox, window, _| {
            let (moved, over) = (trigger.clone(), hitbox.clone());
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    moved.point(over.is_hovered(window), window, cx);
                }
            });
            let left = trigger.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    left.point(false, window, cx);
                }
            });
            window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && hitbox.is_hovered(window) {
                    trigger.dismiss(cx);
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The tooltip that the overlay was last asked to show.
#[derive(Default)]
struct Shown(Option<WeakFocusHandle>);

impl Global for Shown {}

/// What one [`tooltip`] on the screen knows about its child.
struct Trigger {
    focus: FocusHandle,
    text: RefCell<String>,
    /// Where the child shows.
    bounds: Cell<Bounds<Pixels>>,
    pointed: Cell<bool>,
    tip: Rc<Cell<Tip>>,
}

/// How far the tooltip of one trigger has come.
#[derive(Clone, Copy, PartialEq, Default)]
enum Tip {
    /// It may still be on the screen for a moment, on its way out.
    #[default]
    Hidden,
    Asked,
    Drawn,
}

impl Trigger {
    /// The trigger, and what has to be kept for it to hear about the keyboard and its removal.
    fn new(window: &mut Window, cx: &mut App) -> (Rc<Self>, Rc<impl Sized + use<>>) {
        let trigger = Rc::new(Self {
            focus: cx.focus_handle(),
            text: RefCell::default(),
            bounds: Cell::default(),
            pointed: Cell::default(),
            tip: Rc::default(),
        });
        let (focused, blurred, typed) = (trigger.clone(), trigger.clone(), trigger.clone());
        let focus_in = window.on_focus_in(&trigger.focus, cx, move |window, cx| {
            // A click also moves the focus, and must not bring the tooltip up.
            if window.last_input_was_keyboard() {
                focused.show(window, cx);
            }
        });
        let focus_out = window.on_focus_out(&trigger.focus, cx, move |_, window, cx| {
            blurred.leave(window, cx);
        });
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            let pressed = matches!(event.keystroke.key.as_str(), "enter" | "space")
                && typed.focus.contains_focused(window, cx);
            let escape = event.keystroke.key == "escape";
            // Escape closes a tooltip that can be seen, and only the next one reaches a dialog.
            if escape && typed.tip.get() == Tip::Drawn && typed.is_shown(cx) {
                cx.stop_propagation();
            }
            if pressed || escape {
                typed.dismiss(cx);
            }
        });
        let id = trigger.focus.downgrade();
        let removed = OnDrop::new(cx, move |cx| {
            if cx.default_global::<Shown>().0.as_ref() == Some(&id) {
                tooltip_overlay(cx).update(cx, |overlay, cx| overlay.hide(cx));
            }
        });
        (trigger, Rc::new((focus_in, focus_out, keys, removed)))
    }

    fn is_shown(&self, cx: &mut App) -> bool {
        cx.default_global::<Shown>().0.as_ref() == Some(&self.focus.downgrade())
    }

    fn point(&self, over: bool, window: &mut Window, cx: &mut App) {
        if self.pointed.replace(over) == over {
            return;
        }
        if over {
            self.show(window, cx);
        } else {
            self.leave(window, cx);
        }
    }

    fn show(&self, window: &mut Window, cx: &mut App) {
        cx.default_global::<Shown>().0 = Some(self.focus.downgrade());
        let text = self.text.borrow().clone();
        self.tip.set(Tip::Asked);
        let tip = self.tip.clone();
        let request = TooltipRequest::new(self.bounds.get(), move |_, cx| {
            // The overlay also draws a tooltip that is on its way out.
            if tip.get() != Tip::Hidden {
                tip.set(Tip::Drawn);
            }
            cx.new(|_| TooltipText(text.clone())).into()
        })
        .with_offset(px(6.));
        tooltip_overlay(cx).update(cx, |overlay, cx| overlay.request_show(request, window, cx));
    }

    /// Hides after the short time that lets the pointer move on to another tooltip.
    fn leave(&self, window: &mut Window, cx: &mut App) {
        self.tip.set(Tip::Hidden);
        // A neighbour may have asked already, and must not lose its request.
        if self.is_shown(cx) {
            tooltip_overlay(cx).update(cx, |overlay, cx| overlay.request_hide(window, cx));
        }
    }

    /// Hides at once.
    fn dismiss(&self, cx: &mut App) {
        self.tip.set(Tip::Hidden);
        if self.is_shown(cx) {
            tooltip_overlay(cx).update(cx, |overlay, cx| overlay.hide(cx));
        }
    }
}

struct TooltipText(String);

impl Render for TooltipText {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        panel()
            .id("tooltip-text")
            .role(gpui::Role::Tooltip)
            .aria_label(self.0.clone())
            .test_support()
            .max_w(px(280.))
            .p(px(6.))
            .child(visual_text(&self.0))
    }
}

const TOAST_DURATION: Duration = Duration::from_secs(4);
/// More messages than this push out the oldest.
const TOAST_LIMIT: usize = 3;

static TOASTS: Atom<Vec<Toast>> = atom(Vec::new);
static NEXT_TOAST: Atom<u64> = atom(|| 0);

#[derive(Clone)]
struct Toast {
    id: u64,
    text: String,
    is_error: bool,
}

/// Shows a message for four seconds: `button("Save").on_press(|| toast("Saved"))`.
/// At most three show at once.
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
    TOASTS.update(|toasts| {
        toasts.push(Toast { id, text, is_error });
        toasts.drain(..toasts.len().saturating_sub(TOAST_LIMIT));
    });
    spawn(async move {
        sleep(TOAST_DURATION).await;
        TOASTS.update(|toasts| toasts.retain(|toast| toast.id != id));
    });
}

/// The messages of the whole app. The window draws this above the page and above dialogs.
pub(crate) fn toast_layer() -> AnyView {
    let theme = THEME.get();
    let messages = TOASTS.get().into_iter().map(|toast| {
        let (role, live) = if toast.is_error {
            (gpui::Role::Alert, Live::Assertive)
        } else {
            (gpui::Role::Status, Live::Polite)
        };
        let mut message = panel()
            .max_w(px(360.))
            .p(px(12.))
            // A press on a message must not reach a button or a backdrop behind it.
            .occlude();
        if toast.is_error {
            message = message
                .border_color(theme.danger.hsla())
                .text_color(theme.danger.hsla());
        }
        message
            .id(("toast", toast.id))
            .role(role)
            .aria_label(toast.text.clone())
            .a11y_synthetic_children(move |node| node.parent_node().set_live(live))
            .test_support()
            .child(visual_text(&toast.text))
    });
    let stack = div()
        .absolute()
        .right(px(16.))
        .bottom(px(16.))
        .flex()
        .flex_col()
        .items_end()
        .gap(px(8.))
        .children(messages);
    raw(deferred(stack).with_priority(gpui_base::TOP_PRIORITY))
}
