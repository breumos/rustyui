//! Long lists.

use super::{
    cover::cover,
    layout::LINE,
    shared::{RING, ROOM, focus_ring, keep_in_view, keep_wheel, native, scroll_bar, use_native},
};
use crate::{AnyView, IntoText, Style, View, mount::mount_fn, raw, view::ItemNames};
use gpui::{
    App, Bounds, DefiniteLength, Div, ElementId, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ListAlignment, ListOffset, ListState, ParentElement, Pixels, Point, Role, Size,
    StatefulInteractiveElement, Styled, Window, canvas, div, prelude::FluentBuilder, px,
};
use gpui_base::{A11yDisabledExt, ScrollbarAxis, ScrollbarHandle, TestSupportExt};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    fmt::Debug,
    rc::Rc,
};

/// The height of a list whose parent gives it none.
const MIN_HEIGHT: f32 = 120.;
/// How far beyond the visible area rows are measured, so that scrolling does not show gaps.
const OVERDRAW: f32 = 200.;
/// How many rows without a control Tab passes over at once.
const PASSED_ROWS: usize = 20;

/// Draws a long list, with the same arguments as [`each`](crate::each). `view` only runs for the
/// rows near the visible area. Rows may differ in height.
///
/// Give the list a `.height(..)`, or put it in a column that has a height. It takes the free space
/// there, and is 120 pixels high where nothing bounds it. `.gap(..)` adds space between rows.
///
/// The list scrolls with the wheel. It also scrolls with the arrow keys, Page Up, Page Down, Home
/// and End when it, or a control in one of its rows, has the keyboard. A control keeps the keys
/// that it uses. The list stays where it is when items are added or removed elsewhere, and at the
/// top it shows what is inserted there.
///
/// **State in a row:** a row's own `use_state` follows the item's `key` while the row is visible.
/// **It is dropped when the row scrolls out of view**, and starts again when the row comes back.
/// Keep what must last in the item itself or in an atom.
///
/// Items with the same key are all drawn, and their state is told apart by their order.
///
/// ```no_run
/// # use rustyui::prelude::*;
/// # fn page(names: Vec<String>) -> impl View {
/// list(names, |name| name.clone(), |name| text(name)).height(300)
/// # }
/// ```
pub fn list<T, K, V>(
    items: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K + 'static,
    view: impl Fn(T) -> V + 'static,
) -> List
where
    T: Clone + 'static,
    K: Debug,
    V: View + 'static,
{
    let items: Vec<T> = items.into_iter().collect();
    let mut names = ItemNames::default();
    let keys = items
        .iter()
        .map(|item| names.next(&key(item)).into())
        .collect();
    List {
        frame: div(),
        keys: Rc::new(keys),
        row: Rc::new(move |index| view(items[index].clone()).view()),
        label: None,
    }
}

/// Made with [`list`].
#[must_use = "a list is only drawn when it is returned or placed inside another widget"]
pub struct List {
    frame: Div,
    keys: Rc<Vec<ElementId>>,
    row: Rc<dyn Fn(usize) -> AnyView>,
    label: Option<String>,
}

impl List {
    /// Names the list for screen readers.
    pub fn label<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.label = Some(text.into_text());
        self
    }
}

impl Style for List {
    fn map_frame(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.frame = f(self.frame);
        self
    }
}

impl View for List {
    fn view(self) -> AnyView {
        native(move |window, cx| {
            let state = use_native(|| ListState::new(0, ListAlignment::Top, px(OVERDRAW)));
            let known = use_native(Known::default);
            let focus = use_native(|| cx.focus_handle().tab_stop(true));
            let row_focus = keep_rows(&state, &known, &self.keys, &focus, window, cx);
            tab_to_hidden_rows(&state, &self.keys, &row_focus, window, cx);

            let (frame, gap) = sized(self.frame);

            let view = window.current_view();
            let scrolled = state.clone();
            let rows = rows(
                state.clone(),
                self.keys.clone(),
                self.row,
                gap,
                &focus,
                row_focus,
            );
            let seen = Rc::new(Cell::new(state.logical_scroll_top()));
            let (moved, measured_at) = (state.clone(), seen.clone());
            let measure = state.clone();

            let scrolled_to = Padded(state.clone());
            let frame = keep_in_view(frame, scrolled_to, ScrollbarAxis::Vertical);
            // GPUI's list has moved by the time this hears of the wheel.
            let frame = keep_wheel(frame.id("list"), move || {
                seen.replace(moved.logical_scroll_top()) != moved.logical_scroll_top()
            });

            raw(cover(
                frame
                    .role(Role::List)
                    .aria_size_of_set(self.keys.len())
                    .when_some(self.label, |list, label| list.aria_label(label))
                    .test_support()
                    .track_focus(&focus)
                    .focus_visible(focus_ring)
                    // Also gets the keys that a control in a row does not use.
                    .on_key_down(move |event, _, cx| {
                        if scroll_with_key(&scrolled, event) {
                            cx.notify(view);
                            cx.stop_propagation();
                        }
                    })
                    .child(rows)
                    // Prepainted after the rows, and before the scrollbar reads the heights.
                    .child(
                        canvas(
                            move |_, _, _| {
                                estimate_heights(&measure);
                                measured_at.set(measure.logical_scroll_top());
                            },
                            |_, (), _, _| {},
                        )
                        .absolute(),
                    )
                    .child(scroll_bar(ScrollbarAxis::Vertical, &state))
                    // Tells a scroll around the list where to look when the list gets the keyboard.
                    .a11y_disabled(false),
            ))
        })
    }
}

/// Gives the frame of a list its size, and returns the space between its rows.
fn sized(mut frame: Div) -> (Div, Option<DefiniteLength>) {
    let style = frame.style();
    let (width, height, gap) = (style.size.width, style.size.height, style.gap.height);

    // Growing and then limiting works in a column and in a row alike.
    let mut frame = frame.relative().flex().flex_col().flex_1().min_w_0();
    if let Some(width) = width {
        frame = frame.min_w(width).max_w(width);
    }
    frame = match height {
        Some(height) => frame.min_h(height).max_h(height),
        None => frame.min_h(px(MIN_HEIGHT)),
    };
    (frame, gap)
}

/// The keys of the items at the last drawing.
type Known = Rc<RefCell<Rc<Vec<ElementId>>>>;

/// Brings the list and the handles of its rows up to date with `keys`.
fn keep_rows(
    state: &ListState,
    known: &Known,
    keys: &Rc<Vec<ElementId>>,
    list: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> RowFocus {
    let old = known.replace(keys.clone());
    update_rows(state, &old, keys);
    let row_focus = use_native(RowFocus::default);
    // The row that had the keyboard at the last drawing, looked for before rows that are gone are
    // forgotten.
    let held = use_native(Rc::<RefCell<Option<ElementId>>>::default);
    held.replace(
        row_focus
            .borrow()
            .iter()
            .find(|(_, row)| row.contains_focused(window, cx))
            .map(|(key, _)| key.clone()),
    );
    // A row that scrolls away takes its controls with it. The list then takes the keyboard, so
    // that the scroll keys go on working. After a control that was removed or disabled, Tab goes
    // on from where it was, as anywhere else.
    use_native(|| {
        let (list, held, rows) = (list.clone(), held.clone(), row_focus.clone());
        Rc::new(
            window.on_focus_out(&list.clone(), cx, move |_, window, cx| {
                let lost = window
                    .focused(cx)
                    .is_none_or(|focused| !focused.is_rendered(window));
                let scrolled_away = held.borrow().as_ref().is_some_and(|key| {
                    let row = rows.borrow().get(key).cloned();
                    row.is_some_and(|row| !row.is_rendered(window))
                });
                if lost && scrolled_away && list.is_rendered(window) {
                    window.focus(&list, cx);
                }
            }),
        )
    });
    if old != *keys {
        let kept: HashSet<_> = keys.iter().collect();
        row_focus.borrow_mut().retain(|key, _| kept.contains(key));
    }
    row_focus
}

/// Listens for a Tab that has to go to a row that does not show yet.
fn tab_to_hidden_rows(
    state: &ListState,
    keys: &Rc<Vec<ElementId>>,
    row_focus: &RowFocus,
    window: &mut Window,
    cx: &mut App,
) {
    // What had the keyboard when this was drawn. A Tab that something else has moved by now is
    // not looked at.
    let drawn = use_native(Rc::<RefCell<Option<FocusHandle>>>::default);
    drawn.replace(window.focused(cx));
    let tabbed = use_native(Rc::<RefCell<Option<Rows>>>::default);
    tabbed.replace(Some(Rows {
        state: state.clone(),
        keys: keys.clone(),
        focus: row_focus.clone(),
    }));
    use_native(|| {
        Rc::new(cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            let held = key.modifiers.control || key.modifiers.alt || key.modifiers.platform;
            if key.key == "tab"
                && !held
                && window.focused(cx) == *drawn.borrow()
                && let Some(rows) = tabbed.borrow().as_ref()
            {
                tab_to_hidden_row(rows, key.modifiers.shift, window, cx);
            }
        }))
    });
}

/// The rows themselves. GPUI builds only those near the visible area.
fn rows(
    state: ListState,
    keys: Rc<Vec<ElementId>>,
    row: Rc<dyn Fn(usize) -> AnyView>,
    gap: Option<DefiniteLength>,
    list: &FocusHandle,
    focus: RowFocus,
) -> impl IntoElement {
    let count = keys.len();
    let list = list.clone();
    gpui::list(state, move |index, _, cx| {
        let row = row.clone();
        let mut focus = focus.borrow_mut();
        let focus = focus
            .entry(keys[index].clone())
            .or_insert_with(|| cx.focus_handle());
        let list = list.clone();
        div()
            // The key gives each row its own state.
            .id(keys[index].clone())
            .track_focus(focus)
            // A press on a row gives the keyboard to the list, not to the row.
            .on_any_mouse_down(move |_, window, cx| {
                if !window.default_prevented() {
                    window.focus(&list, cx);
                    window.prevent_default();
                }
            })
            .role(Role::ListItem)
            .aria_position_in_set(index)
            .aria_size_of_set(count)
            .w_full()
            .when_some(gap.filter(|_| index + 1 < count), |item, gap| item.pb(gap))
            .child(mount_fn(move |_, _| row(index)).0)
            .into_any_element()
    })
    .flex_1()
    .min_h_0()
    .self_stretch()
    // Rows are cut off at the edge of this element, so the padding is what keeps the ring of a
    // control in a row whole. To the left the list reaches out by as much, so rows line up with
    // what is around it. Not up and down, where rows would pass over the ring of the list. To the
    // right the padding is the room for the scrollbar.
    .ml(px(-RING))
    .p(px(RING))
    .pr(px(ROOM))
}

/// The scroll position of a list, with the padding that GPUI leaves out of the size of the content.
struct Padded(ListState);

impl ScrollbarHandle for Padded {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        ScrollbarHandle::viewport_bounds(&self.0)
    }

    fn offset(&self) -> Point<Pixels> {
        ScrollbarHandle::offset(&self.0)
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        ScrollbarHandle::set_offset(&self.0, offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        let mut content = ScrollbarHandle::content_size(&self.0);
        content.height += px(2. * RING);
        content
    }
}

/// The handle of each row that was built, to know which row has the keyboard.
type RowFocus = Rc<RefCell<HashMap<ElementId, FocusHandle>>>;

/// The keys of the rows, and which of them has the keyboard.
struct Rows {
    state: ListState,
    keys: Rc<Vec<ElementId>>,
    focus: RowFocus,
}

/// Gives the keyboard to the first control in `row`, or to the last one when going `back`, and
/// returns whether the row has a control.
fn focus_in_row(row: &FocusHandle, back: bool, window: &mut Window, cx: &mut App) -> bool {
    window.focus(row, cx);
    window.focus_next(cx);
    if !row.contains_focused(window, cx) {
        return false;
    }
    if back {
        while let Some(last) = window.focused(cx) {
            window.focus_next(cx);
            if !row.contains_focused(window, cx) || window.focused(cx).as_ref() == Some(&last) {
                window.focus(&last, cx);
                break;
            }
        }
    }
    true
}

/// A Tab that would leave the list from a row goes to the next row, also when that row does not
/// show yet, as happens with a large gap or high rows.
fn tab_to_hidden_row(rows: &Rows, back: bool, window: &mut Window, cx: &mut App) {
    let handles = rows.focus.borrow().clone();
    let handle = |index: usize| rows.keys.get(index).and_then(|key| handles.get(key));
    let Some(current) = window.focused(cx) else {
        return;
    };
    let row = (0..rows.keys.len())
        .find(|&row| handle(row).is_some_and(|row| row.contains_focused(window, cx)));
    let Some(row) = row else { return };
    let neighbour = |row: usize| {
        let next = if back {
            row.checked_sub(1)
        } else {
            Some(row + 1)
        };
        next.filter(|&next| next < rows.keys.len())
    };
    let step = if back {
        Window::focus_prev
    } else {
        Window::focus_next
    };

    // GPUI only says where Tab goes by going there.
    step(window, cx);
    let stays = handle(row).is_some_and(|row| row.contains_focused(window, cx));
    window.focus(&current, cx);
    let shows = |row| handle(row).is_some_and(|row| row.is_rendered(window));
    let Some(next) = neighbour(row).filter(|&next| !stays && !shows(next)) else {
        return;
    };

    cx.stop_propagation();
    let top = rows.state.logical_scroll_top();
    let (rows_state, keys, focus) = (rows.state.clone(), rows.keys.clone(), rows.focus.clone());
    // Not now: GPUI is still handling the key with what was drawn last.
    window.defer(cx, move |window, cx| {
        let mut next = Some(next);
        // Rows without a control are passed over, but not all of a long list.
        for _ in 0..PASSED_ROWS {
            let Some(index) = next else { break };
            // Twice: the height of a row is a guess until it has been drawn.
            for _ in 0..2 {
                rows_state.scroll_to_reveal_item(index);
                window.refresh();
                window.draw(cx).clear(cx);
            }
            // A row and its gap can be higher than the list. Its start is what has to show.
            let view = rows_state.viewport_bounds();
            let above = |row: Bounds<Pixels>| row.top() < view.top();
            if rows_state.bounds_for_item(index).is_some_and(above) {
                rows_state.scroll_to(ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.),
                });
                window.refresh();
                window.draw(cx).clear(cx);
            }
            let handle = focus.borrow().get(&keys[index]).cloned();
            let Some(row) = handle else { break };
            if focus_in_row(&row, back, window, cx) {
                return;
            }
            next = if back {
                index.checked_sub(1)
            } else {
                Some(index + 1).filter(|&next| next < keys.len())
            };
        }
        // No row that way has a control, so Tab leaves the list after all.
        rows_state.scroll_to(top);
        window.refresh();
        window.draw(cx).clear(cx);
        window.focus(&current, cx);
        step(window, cx);
    });
}

/// Tells GPUI which rows are new or gone, and keeps the row at the top where it is.
fn update_rows(state: &ListState, old: &[ElementId], new: &[ElementId]) {
    if old == new {
        return;
    }
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let top = state.logical_scroll_top();
    state.splice(start..old.len() - end, new.len() - start - end);

    if top.item_ix == 0 && top.offset_in_item == px(0.) {
        state.scroll_to(ListOffset::default());
    } else if let Some(key) = old.get(top.item_ix)
        && let Some(index) = new.iter().position(|new| new == key)
    {
        state.scroll_to(ListOffset {
            item_ix: index,
            offset_in_item: top.offset_in_item,
        });
    }
}

/// GPUI counts a row that it has not measured as having no height. Scrolling past such rows would
/// jump, and the scrollbar would ignore them, so they get the average height of the measured ones.
fn estimate_heights(state: &ListState) {
    // `None` means that some heights are unknown, or that there is nothing to scroll.
    if state.is_scrolled_to_end().is_some() {
        return;
    }
    let top = state.logical_scroll_top().item_ix;
    let (mut total, mut rows) = (px(0.), 0);
    while let Some(bounds) = state.bounds_for_item(top + rows) {
        total += bounds.size.height;
        rows += 1;
    }
    if rows > 0 && rows < state.item_count() {
        drop(state.clone().with_uniform_item_height(total / rows as f32));
    }
}

/// Scrolls for a key, and returns whether it is one that scrolls.
fn scroll_with_key(state: &ListState, event: &KeyDownEvent) -> bool {
    if event.keystroke.modifiers.modified() {
        return false;
    }
    let page: Pixels = state.viewport_bounds().size.height * 0.9;
    match event.keystroke.key.as_str() {
        "up" => state.scroll_by(px(-LINE)),
        "down" => state.scroll_by(px(LINE)),
        "pageup" => state.scroll_by(-page),
        "pagedown" => state.scroll_by(page),
        "home" => state.scroll_to(ListOffset::default()),
        "end" => state.scroll_to_end(),
        _ => return false,
    }
    true
}
