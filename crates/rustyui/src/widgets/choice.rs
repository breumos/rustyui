//! Choosing one of several options.

use super::{
    cover::cover,
    media::svg_icon,
    shared::{
        CONTROL_HEIGHT, field, field_box, fit, focus_ring, native, panel, thin_scrollbar, tints,
        use_native, visual_text,
    },
    toggle::{mark, marked},
};
use crate::{AnyView, Bind, IntoText, Read, State, THEME, View, Write, icons, raw, use_state};
use gpui::{
    Anchor, App, Bounds, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseMoveEvent, ParentElement, Pixels, ScrollHandle, StatefulInteractiveElement, Styled,
    Window, anchored, canvas, div, point, px,
};
use gpui_base::{
    Popup, Radio, Scrollbar, ScrollbarMode, TestSupportExt,
    actions::{Cancel, Confirm, SelectDown, SelectUp},
};
use std::{cell::Cell, cell::RefCell, rc::Rc, time::Duration};

/// The space between a select and its list of options, and between that list and the window.
const GAP: f32 = 4.;
const EDGE: f32 = 8.;
/// A longer list of options scrolls.
const LIST_HEIGHT: f32 = 320.;
/// Letters typed further apart than this start a new search.
const TYPING_PAUSE: Duration = Duration::from_secs(1);

/// A field that opens a list to choose one value from. `options` holds each value with its text.
pub fn select<T, Text, LabelKind, TextKind>(
    label: impl IntoText<LabelKind>,
    value: impl Into<Bind<T>>,
    options: impl IntoIterator<Item = (T, Text)>,
) -> Select<T>
where
    T: Clone + PartialEq + 'static,
    Text: IntoText<TextKind>,
{
    Select {
        choice: Choice::new(label.into_text(), value.into(), options),
        placeholder: String::new(),
    }
}

/// Made with [`select`].
#[must_use = "a control is only drawn when it is returned or placed inside another widget"]
pub struct Select<T> {
    choice: Choice<T>,
    placeholder: String,
}

impl<T> Select<T> {
    /// Shown while the value is none of the options.
    pub fn placeholder<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.placeholder = text.into_text();
        self
    }

    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.choice.hide_label = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.choice.disabled = disabled;
        self
    }
}

impl<T: Clone + PartialEq + 'static> View for Select<T> {
    fn view(self) -> AnyView {
        native(move |window, cx| self.build(window, cx))
    }
}

/// What the list of a select keeps while it is on the screen.
#[derive(Clone)]
struct Opener {
    open: State<bool>,
    /// The option that the arrow keys are on.
    active: State<usize>,
    button: FocusHandle,
    list: FocusHandle,
    scroll: ScrollHandle,
}

impl Opener {
    fn point_at(&self, index: usize) {
        self.active.set(index);
        self.scroll.scroll_to_item(index);
    }

    fn close(&self, window: &mut Window, cx: &mut App) {
        self.open.set(false);
        window.focus(&self.button, cx);
    }
}

impl<T: Clone + PartialEq + 'static> Select<T> {
    fn build(self, window: &mut Window, cx: &mut App) -> AnyView {
        let Choice {
            label,
            value,
            options,
            hide_label,
            disabled,
        } = self.choice;
        let theme = THEME.get();
        let current = value.get();
        let chosen = options.iter().position(|(option, _)| *option == current);
        let shown = chosen.map_or(self.placeholder, |index| options[index].1.clone());

        let opener = Opener {
            open: use_state(false),
            active: use_state(0),
            button: use_native(|| cx.focus_handle()),
            list: use_native(|| cx.focus_handle()),
            scroll: use_native(ScrollHandle::new),
        };
        let typed = use_native(|| {
            let now = cx.background_executor().now();
            Rc::new(RefCell::new((String::new(), now)))
        });
        // The list is drawn after the whole page, so Tab would go on from there, to the first
        // control. It goes on from the button instead.
        use_native(|| {
            let (list, button) = (opener.list.clone(), opener.button.clone());
            Rc::new(cx.intercept_keystrokes(move |event, window, cx| {
                if event.keystroke.key == "tab" && list.is_focused(window) {
                    window.focus(&button, cx);
                }
            }))
        });
        // Where the button was drawn last, to know on which side there is room.
        let place = use_native(|| Rc::new(Cell::new(Bounds::<Pixels>::default())));
        // The list is open for as long as it has the keyboard, so Tab closes it too. A select
        // that is disabled while open must not come back open either.
        let is_open = opener.open.get() && !disabled && opener.list.is_focused(window);
        if opener.open.get() && !is_open {
            let open = opener.open;
            cx.defer(move |_| open.set(false));
        }

        let show = {
            let (opener, typed) = (opener.clone(), typed.clone());
            Rc::new(move || {
                typed.borrow_mut().0.clear();
                opener.open.set(true);
                opener.point_at(chosen.unwrap_or(0));
            })
        };

        let bounds = place.get();
        let ring = opener.button.is_focused(window) && window.last_input_was_keyboard();
        let mut button = field_box(disabled)
            .id("button")
            .relative()
            .justify_between()
            .gap(px(8.))
            .child(
                visual_text(&shown).truncate().text_color(
                    if chosen.is_some() {
                        theme.text
                    } else {
                        theme.muted_text
                    }
                    .hsla(),
                ),
            )
            .child(svg_icon(
                icons::path("chevron_down"),
                Some(theme.muted_text),
                16.,
            ))
            .child(
                canvas(move |bounds, _, _| place.set(bounds), |_, (), _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            );
        if ring {
            *button.style() = focus_ring(button.style().clone());
        }
        if !disabled {
            let (opener, show) = (opener.clone(), show.clone());
            let (hovered, pressed) = tints();
            button = button
                .cursor_pointer()
                .hover(|style| style.bg(hovered))
                .active(|style| style.bg(pressed))
                .on_click(move |_, window, cx| {
                    show();
                    window.focus(&opener.list, cx);
                });
        }

        // The list goes below the button, or above it where only that side has room for it.
        let count = options.len();
        let wanted = (count as f32 * CONTROL_HEIGHT + 2. * GAP + 2.).min(LIST_HEIGHT);
        let below = f32::from(window.viewport_size().height - bounds.bottom()) - GAP - EDGE;
        let above = f32::from(bounds.top()) - GAP - EDGE;
        let upwards = below < wanted && above > below;
        let room = wanted.min(if upwards { above } else { below });

        let content = is_open.then(|| {
            let scroll = opener.scroll.clone();
            let options: Rc<Vec<(T, String)>> = Rc::new(options);
            let active = opener.active.get().min(count.saturating_sub(1));
            let choose = {
                let (opener, options, value) = (opener.clone(), options.clone(), value.clone());
                Rc::new(move |index: usize, window: &mut Window, cx: &mut App| {
                    if let Some((option, _)) = options.get(index) {
                        value.set(option.clone());
                    }
                    opener.close(window, cx);
                })
            };
            let rows = options.iter().enumerate().map(|(index, (_, text))| {
                let (opener, choose) = (opener.clone(), choose.clone());
                let is_chosen = chosen == Some(index);
                let mark = if index == active {
                    theme.on_primary
                } else {
                    theme.primary
                };
                let check = is_chosen.then(|| svg_icon(icons::path("check"), Some(mark), 16.));
                let mut row = div()
                    .id(index)
                    .role(gpui::Role::ListBoxOption)
                    .aria_label(text.clone())
                    .aria_selected(is_chosen)
                    .test_support()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(CONTROL_HEIGHT))
                    .px(px(8.))
                    .rounded(px(theme.radius))
                    .cursor_pointer()
                    .on_mouse_move(move |_: &MouseMoveEvent, _, _| {
                        if opener.active.get() != index {
                            opener.active.set(index);
                        }
                    })
                    .on_click(move |_, window, cx| choose(index, window, cx))
                    .child(div().flex_none().size(px(16.)).children(check))
                    .child(visual_text(text).whitespace_nowrap());
                if index == active {
                    row = row
                        .bg(theme.primary.hsla())
                        .text_color(theme.on_primary.hsla())
                        .aria_active_descendant();
                }
                row
            });

            let list = div()
                .id("list")
                .role(gpui::Role::ListBox)
                .aria_label(label.clone())
                .track_focus(&opener.list)
                .track_scroll(&opener.scroll)
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .max_h(px((room - 2. * GAP - 2.).max(CONTROL_HEIGHT)))
                .on_action({
                    let opener = opener.clone();
                    move |_: &SelectUp, _, _| opener.point_at(active.saturating_sub(1))
                })
                .on_action({
                    let opener = opener.clone();
                    move |_: &SelectDown, _, _| {
                        opener.point_at((active + 1).min(count.saturating_sub(1)));
                    }
                })
                .on_action({
                    let choose = choose.clone();
                    move |_: &Confirm, window, cx| choose(active, window, cx)
                })
                .on_action({
                    let opener = opener.clone();
                    move |_: &Cancel, window, cx| opener.close(window, cx)
                })
                .on_key_down({
                    let (opener, options) = (opener.clone(), options.clone());
                    move |event: &KeyDownEvent, _, cx| {
                        let key = &event.keystroke;
                        if key.modifiers.control || key.modifiers.alt || key.modifiers.platform {
                            return;
                        }
                        let found = match key.key.as_str() {
                            "home" => Some(0),
                            "end" => Some(count.saturating_sub(1)),
                            _ => {
                                let Some(letters) = &key.key_char else {
                                    return;
                                };
                                if letters.chars().any(char::is_control) {
                                    return;
                                }
                                let now = cx.background_executor().now();
                                let mut typed = typed.borrow_mut();
                                if now.duration_since(typed.1) > TYPING_PAUSE {
                                    typed.0.clear();
                                }
                                typed.0.push_str(&letters.to_lowercase());
                                typed.1 = now;
                                find(&options, &typed.0, active)
                            }
                        };
                        if let Some(index) = found {
                            opener.point_at(index);
                        }
                        cx.stop_propagation();
                    }
                })
                .children(rows);

            let opener = opener.clone();
            // Under the list and over the rest of the window, the button too: a press out there
            // closes the list and does nothing else.
            let viewport = window.viewport_size();
            let outside = div()
                .w(viewport.width)
                .h(viewport.height)
                .occlude()
                .on_any_mouse_down(move |_, window, cx| {
                    cx.stop_propagation();
                    window.prevent_default();
                    opener.close(window, cx);
                });
            let bar = Scrollbar::vertical(&scroll)
                .mode(ScrollbarMode::Always)
                .styles(thin_scrollbar);
            // The padding is out here, so that scrolled options stop short of the edge.
            let options = panel()
                .p(px(GAP))
                .min_w(bounds.size.width)
                .occlude()
                .child(div().relative().flex().flex_col().child(list).child(bar));
            div()
                .child(anchored().position(point(px(0.), px(0.))).child(outside))
                .child(options)
        });

        let mut popup = Popup::new("popup", button)
            .anchor(if upwards {
                Anchor::BottomLeft
            } else {
                Anchor::TopLeft
            })
            .offset(px(GAP));
        if let Some(content) = content {
            popup = popup.content(content);
        }

        let mut control = gpui_base::Select::new("select")
            .open(is_open)
            .disabled(disabled)
            .focus_handle(&opener.button)
            .content_focus_handle(&opener.list)
            .accessibility_label(label.clone())
            .on_open_change(move |open, _, _| {
                if open {
                    show();
                } else {
                    opener.open.set(false);
                }
            })
            .child(popup);
        if !shown.is_empty() {
            control = control.accessibility_value(shown);
        }
        raw(cover(field(&label, hide_label, control.into_any_element())))
    }
}

/// The option that starts with what was typed, looking from `active` on. The same letter again
/// goes to the next option that starts with it.
fn find<T>(options: &[(T, String)], typed: &str, active: usize) -> Option<usize> {
    let first = typed.chars().next()?;
    let repeated = typed.chars().all(|letter| letter == first);
    let (wanted, from) = if repeated {
        (first.to_string(), active + 1)
    } else {
        (typed.to_string(), active)
    };
    (0..options.len())
        .map(|step| (from + step) % options.len())
        .find(|&index| options[index].1.to_lowercase().starts_with(&wanted))
}

/// Shows all options at once, to choose one from. `options` holds each value with its text.
pub fn radio_group<T, Text, LabelKind, TextKind>(
    label: impl IntoText<LabelKind>,
    value: impl Into<Bind<T>>,
    options: impl IntoIterator<Item = (T, Text)>,
) -> RadioGroup<T>
where
    T: Clone + PartialEq + 'static,
    Text: IntoText<TextKind>,
{
    RadioGroup(Choice::new(label.into_text(), value.into(), options))
}

/// Made with [`radio_group`].
#[must_use = "a control is only drawn when it is returned or placed inside another widget"]
pub struct RadioGroup<T>(Choice<T>);

impl<T> RadioGroup<T> {
    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.0.hide_label = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.0.disabled = disabled;
        self
    }
}

impl<T: Clone + PartialEq + 'static> View for RadioGroup<T> {
    fn view(self) -> AnyView {
        // The bind is read when drawn: a group may be made inside `with` of its own value.
        native(move |_, _| self.0.view())
    }
}

/// What both controls have in common.
struct Choice<T> {
    label: String,
    value: Bind<T>,
    options: Vec<(T, String)>,
    hide_label: bool,
    disabled: bool,
}

impl<T: Clone + PartialEq + 'static> Choice<T> {
    fn new<Text: IntoText<Kind>, Kind>(
        label: String,
        value: Bind<T>,
        options: impl IntoIterator<Item = (T, Text)>,
    ) -> Self {
        let options = options.into_iter();
        Self {
            label,
            value,
            options: options
                .map(|(value, text)| (value, text.into_text()))
                .collect(),
            hide_label: false,
            disabled: false,
        }
    }

    /// The options as a plain list of radio buttons.
    fn view(self) -> AnyView {
        let current = self.value.get();
        let (disabled, count) = (self.disabled, self.options.len());
        let options = self.options.into_iter().enumerate();
        let buttons = options.map(|(index, (option, text))| {
            let (value, chosen) = (self.value.clone(), option == current);
            let dot = chosen.then(|| {
                let color = THEME.get().on_primary;
                div().size(px(6.)).rounded_full().bg(color.hsla())
            });
            let radio = Radio::new(index)
                .checked(chosen)
                .disabled(disabled)
                .set_position(index + 1, count)
                .accessibility_label(text.clone())
                .on_change(move |_, _, _, _| value.set(option.clone()))
                .focus_visible(focus_ring);
            fit(marked(radio, disabled)
                .child(mark(chosen).justify_center().rounded_full().children(dot))
                .child(visual_text(&text)))
        });
        let group = gpui_base::RadioGroup::new("options")
            .aria_label(self.label.clone())
            .flex()
            .flex_col()
            .children(buttons);
        raw(field(
            &self.label,
            self.hide_label,
            group.into_any_element(),
        ))
    }
}
