//! Choosing one of several options.

use super::{
    cover::cover,
    media::svg_icon,
    scrollbar::{keep_scroll_keys, scroll_bar},
    shared::Extent,
    shared::{
        click_away, control_height, field, field_box, fit, keys_ring, mark, marked, native, panel,
        ring_if, tinted_by_pointer, use_native, visual_text,
    },
};
use crate::{
    AnyView, Bind, IntoText, Length, Read, State, THEME, View, Write, icons, input::shows_focus,
    raw, runtime, use_state,
};
use gpui::{
    Anchor, App, Bounds, Div, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    MouseMoveEvent, ParentElement, Pixels, ScrollHandle, Stateful, StatefulInteractiveElement,
    Styled, Window, anchored, canvas, div, point, px,
};
use gpui_base::{
    Popup, Radio, ScrollbarAxis, TestSupportExt,
    actions::{Cancel, Confirm, SelectDown, SelectUp},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

/// The space between a select and its list of options, and inside the panel of that list.
const GAP: f32 = 4.;
/// How far the list of options stays from the edge of the window.
const EDGE: f32 = 8.;
/// The height in pixels from which a list of options scrolls.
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
        extent: Extent::default(),
    }
}

/// Made with [`select`].
#[must_use = "a control is only drawn when it is returned or placed inside another widget"]
pub struct Select<T> {
    choice: Choice<T>,
    placeholder: String,
    extent: Extent,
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

    /// Sets the width. A parent does not shrink it, unless it is a part of the parent, as in
    /// `.width(percent(50))`.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.extent.width = Some(width.into());
        self
    }

    /// Takes the free room of a row, or the width of a column. The height stays.
    pub fn grow(mut self) -> Self {
        self.extent.grow = true;
        self
    }

    /// A disabled control ignores mouse and keyboard and is skipped by Tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.choice.disabled = disabled;
        self
    }
}

impl<T: Clone + PartialEq + 'static> View for Select<T> {
    fn view(self) -> AnyView {
        self.extent.announce();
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
    /// The option the list points at now, which keys that arrived since the last drawing may have
    /// moved.
    fn current(&self, last: usize) -> usize {
        self.active.get().min(last)
    }

    fn point_at(&self, index: usize) {
        self.active.set(index);
        self.scroll.scroll_to_item(index);
    }

    fn close(&self, window: &mut Window, cx: &mut App) {
        self.open.set(false);
        window.focus(&self.button, cx);
    }
}

/// The options of a select with their texts, shared by the handlers of the list.
type Options<T> = Rc<Vec<(T, String)>>;

/// Picks the option at a position, and closes the list.
type Choose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A pick that arrived while the screen was out of date, with what it was picked for. It waits for
/// the next drawing, to be checked against the options of then. The widget keeps it, so if the
/// widget is removed before that drawing, the pick is dropped with it.
type Waiting<T> = Rc<RefCell<Option<(T, Bind<T>)>>>;

/// Writes a pick at once, unless the screen is out of date and what was picked may be gone.
fn pick<T: Clone + 'static>(
    option: &T,
    value: &Bind<T>,
    waiting: &Waiting<T>,
    window: &mut Window,
) {
    if runtime::out_of_date() {
        *waiting.borrow_mut() = Some((option.clone(), value.clone()));
        // The waiting pick is not in a `State`, so it redraws nothing by itself, and what is
        // pending may be a change to nothing that this widget reads.
        window.refresh();
    } else {
        value.set(option.clone());
    }
}

/// The bound value. A pick that waited is written if its option is still listed, to what it was
/// picked for: by now `value` may stand for something else. The write draws the widget again.
fn take_pick<T: Clone + PartialEq + 'static>(
    value: &Bind<T>,
    waiting: &Waiting<T>,
    options: &[(T, String)],
    cx: &mut App,
) -> T {
    let listed = |(pick, _): &(T, Bind<T>)| options.iter().any(|(option, _)| option == pick);
    if let Some((pick, picked_for)) = waiting.borrow_mut().take().filter(listed) {
        cx.defer(move |_| picked_for.set(pick));
    }
    value.get()
}

/// What was typed to find an option.
struct TypeAhead {
    text: String,
    last: Instant,
}

impl TypeAhead {
    /// Adds what was typed and returns the option that it finds, looking from `active` on.
    fn push<T>(
        &mut self,
        letters: &str,
        now: Instant,
        options: &[(T, String)],
        active: usize,
    ) -> Option<usize> {
        if now.duration_since(self.last) > TYPING_PAUSE {
            self.text.clear();
        }
        self.text.push_str(&letters.to_lowercase());
        self.last = now;
        find(options, &self.text, active)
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
        let waiting = use_native(Waiting::<T>::default);
        let current = take_pick(&value, &waiting, &options, cx);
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
            let last = cx.background_executor().now();
            let text = String::new();
            Rc::new(RefCell::new(TypeAhead { text, last }))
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

        let show: Rc<dyn Fn()> = {
            let (opener, typed) = (opener.clone(), typed.clone());
            Rc::new(move || {
                typed.borrow_mut().text.clear();
                opener.open.set(true);
                opener.point_at(chosen.unwrap_or(0));
            })
        };

        let bounds = place.get();
        let button = closed_box(&shown, chosen.is_some(), disabled, place);
        let button = opening(button, disabled, &opener, show.clone(), (window, cx));

        // The list goes below the button, or above it where only that side has room for it.
        let wanted =
            (options.len() as f32 * THEME.with(control_height) + 2. * GAP + 2.).min(LIST_HEIGHT);
        let below = f32::from(window.viewport_size().height - bounds.bottom()) - GAP - EDGE;
        let above = f32::from(bounds.top()) - GAP - EDGE;
        let upwards = below < wanted && above > below;
        let room = wanted.min(if upwards { above } else { below });

        let content = is_open.then(|| {
            let options: Options<T> = Rc::new(options);
            let choose: Choose = {
                let (opener, options) = (opener.clone(), options.clone());
                Rc::new(move |index, window, cx| {
                    if let Some((option, _)) = options.get(index) {
                        // Before closing, which is itself a change that the screen does not show.
                        pick(option, &value, &waiting, window);
                    }
                    opener.close(window, cx);
                })
            };
            let rows = option_rows(&options, chosen, &opener, &choose);
            let list = keyed_list(label.clone(), options, &opener, typed, choose)
                .max_h(px((room - 2. * GAP - 2.).max(THEME.with(control_height))))
                .children(rows);
            drop_down(list, &opener, bounds.size.width, window)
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
        let field = field(&label, hide_label, control.into_any_element());
        raw(cover(self.extent.apply(field)))
    }
}

/// What the closed select shows: the text and a mark that it opens. Writes to `place` where it is.
fn closed_box(
    shown: &str,
    chosen: bool,
    disabled: bool,
    place: Rc<Cell<Bounds<Pixels>>>,
) -> Stateful<Div> {
    let theme = THEME.get();
    let color = if chosen { theme.text } else { theme.muted_text };
    let arrow = icons::path("chevron_down");
    let measure = canvas(move |bounds, _, _| place.set(bounds), |_, (), _, _| {});
    field_box(disabled, &theme)
        .id("button")
        .relative()
        .justify_between()
        .gap(px(8.))
        .child(visual_text(shown).truncate().text_color(color.hsla()))
        .child(svg_icon(arrow, Some(theme.muted_text), 16.))
        .child(measure.absolute().top_0().left_0().size_full())
}

/// Lets a press open the list, and shows the ring while the keyboard is on the select.
fn opening(
    button: Stateful<Div>,
    disabled: bool,
    opener: &Opener,
    show: Rc<dyn Fn()>,
    (window, cx): (&Window, &App),
) -> Stateful<Div> {
    let ring = opener.button.is_focused(window) && shows_focus(window, cx);
    let button = ring_if(button, ring);
    if disabled {
        return button;
    }
    let list = opener.list.clone();
    THEME
        .with(|theme| tinted_by_pointer(button, theme))
        .on_click(move |_, window, cx| {
            show();
            window.focus(&list, cx);
        })
}

fn option_rows<T>(
    options: &[(T, String)],
    chosen: Option<usize>,
    opener: &Opener,
    choose: &Choose,
) -> Vec<impl IntoElement + use<T>> {
    let theme = THEME.get();
    let active = opener.active.get().min(options.len().saturating_sub(1));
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
            .h(px(control_height(&theme)))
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
    rows.collect()
}

/// The list without its rows: it has the keyboard while the select is open.
fn keyed_list<T: 'static>(
    label: String,
    options: Options<T>,
    opener: &Opener,
    typed: Rc<RefCell<TypeAhead>>,
    choose: Choose,
) -> Stateful<Div> {
    let count = options.len();
    let last = count.saturating_sub(1);
    let [up, down, confirm, cancel, search] = std::array::from_fn(|_| opener.clone());
    div()
        .id("list")
        .role(gpui::Role::ListBox)
        .aria_label(label)
        .track_focus(&opener.list)
        .track_scroll(&opener.scroll)
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .on_action(move |_: &SelectUp, _, _| up.point_at(up.current(last).saturating_sub(1)))
        .on_action(move |_: &SelectDown, _, _| down.point_at((down.current(last) + 1).min(last)))
        .on_action(move |_: &Confirm, window, cx| choose(confirm.current(last), window, cx))
        .on_action(move |_: &Cancel, window, cx| cancel.close(window, cx))
        .on_key_down(move |event: &KeyDownEvent, _, cx| {
            let key = &event.keystroke;
            if key.modifiers.control || key.modifiers.alt || key.modifiers.platform {
                return;
            }
            let found = match (key.key.as_str(), &key.key_char) {
                ("home", _) => Some(0),
                ("end", _) => Some(last),
                (_, Some(letters)) if !letters.chars().any(char::is_control) => {
                    let now = cx.background_executor().now();
                    typed
                        .borrow_mut()
                        .push(letters, now, &options, search.current(last))
                }
                _ => return,
            };
            if let Some(index) = found {
                search.point_at(index);
            }
            cx.stop_propagation();
        })
}

/// The open list on its panel, with what closes it beside it.
fn drop_down(list: Stateful<Div>, opener: &Opener, width: Pixels, window: &Window) -> Div {
    // Under the list and over the rest of the window, the button too: a press out there closes
    // the list and does nothing else.
    let viewport = window.viewport_size();
    let outside = div().w(viewport.width).h(viewport.height);
    let closed = opener.clone();
    let outside = click_away(outside, move |_, window, cx| closed.close(window, cx));
    let bar = scroll_bar(ScrollbarAxis::Vertical, &opener.scroll);
    // The padding is out here, so that scrolled options stop short of the edge.
    let options = panel()
        .p(px(GAP))
        .min_w(width)
        .occlude()
        .child(div().relative().flex().flex_col().child(list).child(bar));
    keep_scroll_keys(div())
        .child(anchored().position(point(px(0.), px(0.))).child(outside))
        .child(options)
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

    /// A disabled control ignores mouse and keyboard and is skipped by Tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.0.disabled = disabled;
        self
    }
}

impl<T: Clone + PartialEq + 'static> View for RadioGroup<T> {
    fn view(self) -> AnyView {
        // The bind is read when drawn: a group may be made inside `with` of its own value.
        native(move |window, cx| self.0.view(window, cx))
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
    fn view(self, window: &Window, cx: &mut App) -> AnyView {
        let waiting = use_native(Waiting::<T>::default);
        let current = take_pick(&self.value, &waiting, &self.options, cx);
        let (disabled, count) = (self.disabled, self.options.len());
        let options = self.options.into_iter().enumerate();
        let theme = &THEME.get();
        let buttons = options.map(|(index, (option, text))| {
            let (value, waiting) = (self.value.clone(), waiting.clone());
            let chosen = option == current;
            let dot = chosen.then(|| {
                let color = theme.on_primary.hsla();
                div().size(px(6.)).rounded_full().bg(color)
            });
            let radio = Radio::new(index)
                .checked(chosen)
                .disabled(disabled)
                .set_position(index + 1, count)
                .accessibility_label(text.clone())
                .on_change(move |_, _, window, _| pick(&option, &value, &waiting, window));
            fit(marked(keys_ring(radio, window, cx), disabled, theme)
                .child(
                    mark(chosen, theme)
                        .justify_center()
                        .rounded_full()
                        .children(dot),
                )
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
