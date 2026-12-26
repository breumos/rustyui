//! Long lists.

use super::{
    cover::cover,
    layout::LINE,
    shared::{RING, ROOM, focus_ring, native, thin_scrollbar, use_native},
};
use crate::{AnyView, Style, View, raw, runtime::mount_fn};
use gpui::{
    Bounds, DefiniteLength, Div, ElementId, InteractiveElement, IntoElement, KeyDownEvent,
    ListAlignment, ListOffset, ListState, ParentElement, Pixels, Point, Role, SharedString, Size,
    StatefulInteractiveElement, Styled, canvas, div, prelude::FluentBuilder, px,
};
use gpui_base::{
    A11yDisabledExt, Scrollbar, ScrollbarAxis, ScrollbarHandle, ScrollbarMode, TestSupportExt,
};
use std::{cell::RefCell, collections::HashMap, fmt::Debug, rc::Rc};

/// The height of a list whose parent gives it none.
const MIN_HEIGHT: f32 = 120.;
/// How far beyond the visible area rows are measured, so that scrolling does not show gaps.
const OVERDRAW: f32 = 200.;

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
    let mut seen = HashMap::<SharedString, u64>::new();
    let keys = items
        .iter()
        .map(|item| {
            let key = SharedString::from(format!("{:?}", key(item)));
            let same = seen.entry(key.clone()).or_default();
            *same += 1;
            ElementId::NamedInteger(key, *same)
        })
        .collect();
    List {
        frame: div(),
        keys: Rc::new(keys),
        row: Rc::new(move |index| view(items[index].clone()).view()),
    }
}

/// Made with [`list`].
#[must_use = "a list is only drawn when it is returned or placed inside another widget"]
pub struct List {
    frame: Div,
    keys: Rc<Vec<ElementId>>,
    row: Rc<dyn Fn(usize) -> AnyView>,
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
            let known = use_native(Rc::<RefCell<Rc<Vec<ElementId>>>>::default);
            let focus = use_native(|| cx.focus_handle().tab_stop(true));
            update_rows(&state, &known.replace(self.keys.clone()), &self.keys);
            // A row that scrolls away takes its controls with it. The list then takes the
            // keyboard, so that the scroll keys go on working.
            use_native(|| {
                let list = focus.clone();
                Rc::new(window.on_focus_out(&focus, cx, move |_, window, cx| {
                    let lost = window
                        .focused(cx)
                        .is_none_or(|focused| !focused.is_rendered(window));
                    if lost && list.is_rendered(window) {
                        window.focus(&list, cx);
                    }
                }))
            });

            let mut frame = self.frame;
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

            let view = window.current_view();
            let scrolled = state.clone();
            let rows = rows(state.clone(), self.keys.clone(), self.row, gap);
            let measure = state.clone();

            let revealing = Rc::new(Revealing(state.clone()));
            let frame = Scrollbar::bind_scroll_parent(frame, revealing, ScrollbarAxis::Vertical);

            raw(cover(
                frame
                    .id("list")
                    .role(Role::List)
                    .aria_size_of_set(self.keys.len())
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
                        canvas(move |_, _, _| estimate_heights(&measure), |_, (), _, _| {})
                            .absolute(),
                    )
                    .child(
                        Scrollbar::vertical(&state)
                            .mode(ScrollbarMode::Always)
                            .styles(thin_scrollbar),
                    )
                    // Tells a scroll around the list where to look when the list gets the keyboard.
                    .a11y_disabled(false),
            ))
        })
    }
}

/// The rows themselves. GPUI builds only those near the visible area.
fn rows(
    state: ListState,
    keys: Rc<Vec<ElementId>>,
    row: Rc<dyn Fn(usize) -> AnyView>,
    gap: Option<DefiniteLength>,
) -> impl IntoElement {
    let count = keys.len();
    gpui::list(state, move |index, _, _| {
        let row = row.clone();
        div()
            // The key gives each row its own state.
            .id(keys[index].clone())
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

/// A list position that goes further when it brings a control into view. The next row then shows
/// in part: Tab only reaches rows that show, and it scrolls a row that shows in part.
struct Revealing(ListState);

impl ScrollbarHandle for Revealing {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        ScrollbarHandle::viewport_bounds(&self.0)
    }

    fn offset(&self) -> Point<Pixels> {
        ScrollbarHandle::offset(&self.0)
    }

    fn set_offset(&self, mut offset: Point<Pixels>) {
        let now = self.offset().y;
        if offset.y != now {
            // Less than a row of controls is high, and more than the usual gap between rows.
            let further = LINE / 2.;
            offset.y += px(if offset.y < now { -further } else { further });
        }
        ScrollbarHandle::set_offset(&self.0, offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        ScrollbarHandle::content_size(&self.0)
    }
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

/// Returns whether the key is one that scrolls.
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
