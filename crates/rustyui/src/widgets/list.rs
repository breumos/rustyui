//! Long lists.

use super::{
    cover::cover,
    lanes::{Vertical, in_row},
    scroll::LINE,
    scrollbar::{keep_in_view, keep_wheel, scroll_bar},
    shared::{RING, ROOM, keys_ring, native, pixels, use_native},
};
use crate::{
    AnyView, IntoText, Style, View,
    mount::{Key, KeyMap, Spot, mount_fn},
    order::{at_index, changes, written_at},
    style::{
        StyleData,
        motion::{Moves, Moving, Values},
        states::{More, Stated},
    },
    view::{ItemKeys, raw_in},
};
use gpui::{
    AnyElement, App, Bounds, ContentMask, DefiniteLength, Div, Element, ElementId, FocusHandle,
    GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, Keystroke,
    LayoutId, ListAlignment, ListOffset, ListState, ParentElement, Pixels, Point, Role, Size,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, canvas, div,
    prelude::FluentBuilder, px, relative,
};
use gpui_base::{A11yDisabledExt, ScrollbarAxis, ScrollbarHandle, TestSupportExt};
use std::{
    cell::{Cell, RefCell},
    hash::Hash,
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
/// there, and is 120 pixels high where nothing bounds it, or its `.max_height(..)` if that is less.
/// `.min_height(..)` takes the place of those 120 pixels. `.gap(..)` adds space between rows.
/// A look such as `hover` does not change the `gap`.
/// A height that is a part of the parent, such as `FULL`, needs a parent that has a height: in one
/// that is as high as its content the list has none, and the 120 pixels do not apply.
///
/// The list scrolls with the wheel. It also scrolls with the arrow keys, Page Up, Page Down, Home
/// and End when it, or a control in one of its rows, has the keyboard. A control keeps the keys
/// that it uses. The list stays where it is when items are added or removed elsewhere, and at the
/// top it shows what is inserted there.
///
/// **State in a row:** a row's own `use_state` follows the item's `key` while the row is visible.
/// **It is dropped when the row scrolls out of view**, and starts again when the row comes back.
/// Only the row that has the keyboard stays, also while it is in a dialog of that row, so nothing
/// that is being typed is lost. Keep what must last in the item itself or in an atom.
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
    K: Hash,
    V: View + 'static,
{
    let items: Vec<T> = items.into_iter().collect();
    let names = items.iter().map(|item| Key::named(&key(item))).collect();
    List {
        style: Box::default(),
        names,
        row: Rc::new(move |index| view(items[index].clone()).view()),
        label: None,
    }
}

/// Made with [`list`].
#[must_use = "a list is only drawn when it is returned or placed inside another widget"]
pub struct List {
    style: Box<StyleData>,
    /// What the app calls each item. Two may have the same name.
    names: Vec<Key>,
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
    fn style_data(&mut self) -> &mut StyleData {
        &mut self.style
    }
}

impl View for List {
    fn view(mut self) -> AnyView {
        let index = self.style.index();
        let in_flow = self.style.in_flow();
        let states = self.style.rare().map(|it| it.states.clone());
        let list = native(move |window, cx| {
            let state = use_native(|| ListState::new(0, ListAlignment::Top, px(OVERDRAW)));
            let known = use_native(Known::default);
            let focus = use_native(|| cx.focus_handle().tab_stop(true));
            let (keys, row_focus) = keep_rows(&state, &known, self.names, cx);
            let count = keys.len();
            tab_to_hidden_rows(&state, &row_focus, window, cx);

            self.style.settle_border();
            let (frame, mut gap) = sized(self.style.base, in_row());
            let transition = states.as_ref().and_then(More::transition);
            if let Some(moves) = transition.and_then(|it| it.moves) {
                gap = moved_gap(&use_native(Rc::default), gap, &moves, window, cx);
            }

            let view = window.current_view();
            let scrolled = state.clone();
            let rows = rows(state.clone(), keys, self.row, gap, &focus, row_focus);
            let seen = Rc::new(Cell::new(state.logical_scroll_top()));
            let (moved, measured_at) = (state.clone(), seen.clone());
            let measure = state.clone();

            let scrolled_to = Padded(state.clone());
            let frame = keep_in_view(frame, scrolled_to, ScrollbarAxis::Vertical);
            // GPUI's list has moved by the time this hears of the wheel.
            let frame = keep_wheel(frame.id("list"), move || {
                seen.replace(moved.logical_scroll_top()) != moved.logical_scroll_top()
            });

            let frame = keys_ring(frame, window, cx)
                .role(Role::List)
                .aria_size_of_set(count)
                .when_some(self.label, |list, label| list.aria_label(label))
                .test_support()
                .track_focus(&focus)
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
                .a11y_disabled(false);
            raw_in(cover(Stated::of(frame, states.as_ref())), in_flow)
        });
        at_index(list, index)
    }
}

/// The frame of a list with the look `style` and its size, and the space between its rows.
fn sized(mut style: StyleRefinement, in_row: bool) -> (Div, Option<DefiniteLength>) {
    let gap = style.gap.height;
    // Growing between a least and a most size works in a column and in a row alike. As in CSS, the
    // least size wins.
    let (least, most) = (&mut style.min_size, &mut style.max_size);
    (least.width, most.width) = match set(style.size.width) {
        Some(width) => between(width, set(least.width), set(most.width)),
        None => (least.width.or(Some(px(0.).into())), most.width),
    };
    (least.height, most.height) = match set(style.size.height) {
        Some(height) => between(height, set(least.height), set(most.height)),
        None => {
            let usual = set(most.height).and_then(pixels).unwrap_or(Pixels::MAX);
            let usual = usual.min(px(MIN_HEIGHT));
            (least.height.or(Some(usual.into())), most.height)
        }
    };
    // Where the most is a part of the parent, the list starts from its size and does not grow.
    let (size, most) = if in_row {
        (style.size.width, style.max_size.width)
    } else {
        (style.size.height, style.max_size.height)
    };
    if set(size).and_then(pixels).is_some() && set(most).is_some_and(|it| pixels(it).is_none()) {
        style.flex_grow.get_or_insert(0.);
        style.flex_shrink.get_or_insert(0.);
        style.flex_basis = style.flex_basis.or(size);
    }
    style.flex_grow.get_or_insert(1.);
    style.flex_shrink.get_or_insert(1.);
    style.flex_basis.get_or_insert(relative(0.).into());

    let mut frame = div();
    *frame.style() = style;
    (frame.flex().flex_col(), gap)
}

/// The space between the rows now, on its way to `gap`.
fn moved_gap(
    moving: &RefCell<Moving>,
    gap: Option<DefiniteLength>,
    moves: &Moves,
    window: &mut Window,
    cx: &App,
) -> Option<DefiniteLength> {
    let mut target = Values::default();
    target.style.gap.height = gap;
    let (now, _) = moving.borrow_mut().step(moves, target, window, cx);
    now.style.gap.height
}

fn set(length: Option<gpui::Length>) -> Option<DefiniteLength> {
    match length {
        Some(gpui::Length::Definite(length)) => Some(length),
        _ => None,
    }
}

/// The least and the most size of something that grows, for it to end up at `size`, or at `least` or
/// `most` where those stop it.
fn between(
    size: DefiniteLength,
    least: Option<DefiniteLength>,
    most: Option<DefiniteLength>,
) -> (Option<gpui::Length>, Option<gpui::Length>) {
    let known = |length: Option<DefiniteLength>, usual| length.map_or(Some(usual), pixels);
    let size_known = pixels(size);
    if let (Some(size), Some(least), Some(most)) =
        (size_known, known(least, px(0.)), known(most, Pixels::MAX))
    {
        let size = Some(size.min(most).max(least).into());
        return (size, size);
    }
    // A part of the parent is unknown here; the flex free space settles it.
    let least = least.unwrap_or(if most.is_some() { px(0.).into() } else { size });
    (Some(least.into()), Some(most.unwrap_or(size).into()))
}

/// What the list keeps from the last drawing.
#[derive(Default)]
struct KnownRows {
    names: Vec<Key>,
    keys: Rc<Vec<Key>>,
    focus: RowFocus,
}

type Known = Rc<RefCell<KnownRows>>;

/// One handle for each row, to know which row has the keyboard.
type RowFocus = Rc<Vec<FocusHandle>>;

/// Brings the list and the handles of its rows up to date with the items that are called `names`.
/// Returns the keys of the items, no two of them the same, and the handles.
fn keep_rows(
    state: &ListState,
    known: &Known,
    names: Vec<Key>,
    cx: &mut App,
) -> (Rc<Vec<Key>>, RowFocus) {
    let mut known = known.borrow_mut();
    // Most drawings, such as those of a scroll, find the same items.
    if known.names != names {
        let mut unique = ItemKeys::of(names.len());
        let keys: Vec<Key> = names.iter().map(|&name| unique.next(name)).collect();
        let mut old: KeyMap<_, _> = known.keys.iter().zip(known.focus.iter()).collect();
        let focus = keys.iter().map(|key| {
            let known = old.remove(key).cloned();
            known.unwrap_or_else(|| cx.focus_handle())
        });
        let focus = focus.collect::<Vec<_>>();
        update_rows(state, &known.keys, &keys, &focus);
        *known = KnownRows {
            names,
            keys: Rc::new(keys),
            focus: Rc::new(focus),
        };
    }
    (known.keys.clone(), known.focus.clone())
}

/// Listens for a Tab that has to go to a row that does not show yet.
fn tab_to_hidden_rows(state: &ListState, row_focus: &RowFocus, window: &mut Window, cx: &mut App) {
    // What had the keyboard when this was drawn. A Tab that something else has moved by now is
    // not looked at.
    let drawn = use_native(Rc::<RefCell<Option<FocusHandle>>>::default);
    drawn.replace(window.focused(cx));
    let tabbed = use_native(Rc::<RefCell<Option<Rows>>>::default);
    tabbed.replace(Some(Rows {
        state: state.clone(),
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
                tab_to_hidden_row(rows, key, key.modifiers.shift, window, cx);
            }
        }))
    });
}

/// The rows themselves. GPUI builds only those near the visible area.
fn rows(
    state: ListState,
    keys: Rc<Vec<Key>>,
    row: Rc<dyn Fn(usize) -> AnyView>,
    gap: Option<DefiniteLength>,
    list: &FocusHandle,
    focus: RowFocus,
) -> impl IntoElement {
    let count = keys.len();
    let list = list.clone();
    let scroll = state.clone();
    let reordered = Rc::new(Cell::new(false));
    gpui::list(state, move |index, _, _| {
        let row = row.clone();
        let list = list.clone();
        // Its key gives each row its own state.
        let key = keys[index];
        let content = mount_fn(move |_, _| row(index)).at(Spot { key, item: None });
        let element = div()
            .id(key.id())
            .track_focus(&focus[index])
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
            .child(Vertical::new(content));
        Row {
            element: element.into_any_element(),
            focus: focus[index].clone(),
            list: scroll.clone(),
            index,
            reordered: reordered.clone(),
        }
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

/// One row, which shows nothing while GPUI only keeps it for the keyboard. GPUI places it right after
/// the rows that show, where its upper edge would be in sight at the end of the list.
struct Row {
    element: AnyElement,
    focus: FocusHandle,
    list: ListState,
    index: usize,
    /// Whether something in any row is not drawn in the written order. The rows share it.
    reordered: Rc<Cell<bool>>,
}

impl Row {
    fn mask(&self, row: Bounds<Pixels>, window: &Window, cx: &App) -> Option<ContentMask<Pixels>> {
        let end = window.content_mask().bounds.bottom() - px(RING + 1.);
        let hidden = row.top() >= end && self.focus.contains_focused(window, cx);
        hidden.then(|| ContentMask {
            bounds: Bounds::new(row.origin, Size::default()),
        })
    }

    /// Scrolls to the part of this row that a field which gets the keyboard `asked` to show.
    fn bring_into_view(
        &self,
        row: Bounds<Pixels>,
        asked: Bounds<Pixels>,
        window: &Window,
        cx: &mut App,
    ) {
        let (list, index) = (self.list.clone(), self.index);
        // The list cannot be moved while it is being drawn.
        window.defer(cx, move |window, _| {
            let view = list.viewport_bounds();
            let from_row = if asked.top() < view.top() {
                asked.top() - row.top()
            } else if asked.bottom() > view.bottom() {
                asked.bottom() - row.top() - (view.size.height - px(2. * RING))
            } else {
                return;
            };
            list.scroll_to(ListOffset {
                item_ix: index,
                offset_in_item: px(0.),
            });
            list.scroll_by(from_row);
            window.refresh();
        });
    }
}

impl Element for Row {
    type RequestLayoutState = ();
    type PrepaintState = Option<ContentMask<Pixels>>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.element.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let mask = self.mask(bounds, window, cx);
        let (reordered, _) =
            changes(|| window.with_content_mask(mask, |window| self.element.prepaint(window, cx)));
        if reordered {
            self.reordered.set(true);
        }
        // `gpui::List` would place its rows again and report their accessibility nodes twice.
        if let Some(asked) = window.take_autoscroll() {
            self.bring_into_view(bounds, asked, window, cx);
        }
        mask
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        mask: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(*mask, |window| {
            if self.reordered.get() {
                written_at(self.index, window, |window| self.element.paint(window, cx));
            } else {
                self.element.paint(window, cx);
            }
        });
    }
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

/// The rows of a list, and which of them has the keyboard.
#[derive(Clone)]
struct Rows {
    state: ListState,
    focus: RowFocus,
}

impl Rows {
    /// Whether any part of a row is in the visible area.
    fn shows(&self, row: usize) -> bool {
        let view = self.state.viewport_bounds();
        let bounds = self.state.bounds_for_item(row);
        bounds.is_some_and(|row| row.bottom() >= view.top() && row.top() <= view.bottom())
    }

    /// Scrolls to a row and draws it now.
    fn reveal(&self, row: usize, window: &mut Window, cx: &mut App) {
        self.state.scroll_to_reveal_item(row);
        window.refresh();
        window.draw(cx).clear(cx);
    }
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
/// show yet, as happens with a large gap or high rows. A row that was scrolled away with the
/// keyboard comes back first.
fn tab_to_hidden_row(
    rows: &Rows,
    keystroke: &Keystroke,
    back: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(current) = window.focused(cx) else {
        return;
    };
    let has_keyboard = |row: &FocusHandle| row.contains_focused(window, cx);
    let Some(row) = rows.focus.iter().position(has_keyboard) else {
        return;
    };
    // Tab stays in the open dialog of a row.
    let dialog = gpui_base::active_focus_trap(window, cx);
    if dialog.is_some_and(|dialog| rows.focus[row].contains(&dialog, window)) {
        return;
    }
    let neighbour = |row: usize| {
        let next = if back {
            row.checked_sub(1)
        } else {
            Some(row + 1)
        };
        next.filter(|&next| next < rows.focus.len())
    };
    let step = if back {
        Window::focus_prev
    } else {
        Window::focus_next
    };

    if !rows.shows(row) {
        cx.stop_propagation();
        let (rows, keystroke) = (rows.clone(), keystroke.clone());
        window.defer(cx, move |window, cx| {
            rows.reveal(row, window, cx);
            if rows.shows(row) {
                window.dispatch_keystroke(keystroke, cx);
            } else {
                step(window, cx);
            }
        });
        return;
    }

    // GPUI only says where Tab goes by going there.
    step(window, cx);
    let stays = rows.focus[row].contains_focused(window, cx);
    window.focus(&current, cx);
    let drawn = |row: usize| rows.focus[row].is_rendered(window);
    let Some(next) = neighbour(row).filter(|&next| !stays && !drawn(next)) else {
        return;
    };

    cx.stop_propagation();
    let top = rows.state.logical_scroll_top();
    let rows = rows.clone();
    // Not now: GPUI is still handling the key with what was drawn last.
    window.defer(cx, move |window, cx| {
        let mut next = Some(next);
        // Rows without a control are passed over, but not all of a long list.
        for _ in 0..PASSED_ROWS {
            let Some(index) = next else { break };
            // Twice: the height of a row is a guess until it has been drawn.
            for _ in 0..2 {
                rows.reveal(index, window, cx);
            }
            // A row and its gap can be higher than the list. Its start is what has to show.
            let view = rows.state.viewport_bounds();
            let above = |row: Bounds<Pixels>| row.top() < view.top();
            if rows.state.bounds_for_item(index).is_some_and(above) {
                rows.state.scroll_to(ListOffset {
                    item_ix: index,
                    offset_in_item: px(0.),
                });
                window.refresh();
                window.draw(cx).clear(cx);
            }
            if focus_in_row(&rows.focus[index], back, window, cx) {
                return;
            }
            next = if back {
                index.checked_sub(1)
            } else {
                Some(index + 1).filter(|&next| next < rows.focus.len())
            };
        }
        // No row that way has a control, so Tab leaves the list after all.
        rows.state.scroll_to(top);
        window.refresh();
        window.draw(cx).clear(cx);
        window.focus(&current, cx);
        step(window, cx);
    });
}

/// Tells GPUI which rows are new or gone, and keeps the row at the top where it is.
fn update_rows(state: &ListState, old: &[Key], new: &[Key], focus: &[FocusHandle]) {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let top = state.logical_scroll_top();
    // GPUI keeps a row that has the keyboard when it is out of view.
    let added = focus[start..new.len() - end].iter().cloned().map(Some);
    state.splice_focusable(start..old.len() - end, added);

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
