//! Parts that several built-in widgets use.

use super::{
    cover::{Fit, cover},
    layout::grown,
};
use crate::{
    AnyView, Color, Length, Read, THEME, Theme, View,
    input::{inside, shows_focus},
    raw, runtime,
};
use gpui::{
    AnyElement, App, AsyncApp, Bounds, BoxShadow, Div, FontWeight, Hsla, InteractiveElement,
    IntoElement, MouseDownEvent, ParentElement, Pixels, Point, SharedString, Size,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, div, point, px, relative,
};
use gpui_base::{
    Scrollbar, ScrollbarAxis, ScrollbarHandle, ScrollbarMode, ScrollbarStyles, TestTextExt,
};
use std::{cell::Cell, mem, panic::Location, rc::Rc};

/// How far the focus ring reaches out of its control.
pub(super) const RING: f32 = 4.;

/// How far a scrollbar reaches into the content.
pub(super) const ROOM: f32 = 8.;

/// `pixels` made for text of 14 pixels, larger where the text of the theme is larger. Smaller text
/// does not make them smaller.
pub(super) fn scaled(pixels: f32, theme: Theme) -> f32 {
    (pixels * theme.text_size.max(14.) / 14.).round()
}

/// The height of buttons and fields.
pub(super) fn control_height(theme: Theme) -> f32 {
    scaled(32., theme)
}

thread_local! {
    /// The size of the control that was made last, for a box around it.
    static MADE: Cell<Option<Extent>> = const { Cell::new(None) };
}

/// How wide a control is, as `.width()` and `.grow()` ask.
#[derive(Clone, Copy, Default)]
pub(super) struct Extent {
    pub(super) width: Option<Length>,
    pub(super) grow: bool,
}

impl Extent {
    /// Puts the size on the outer box of a control.
    pub(super) fn apply(self, mut control: impl Styled + IntoElement + 'static) -> AnyElement {
        if let Some(width) = self.width {
            // Wins over the least width a field has by itself. A part of the parent may shrink, so
            // that two halves with a gap between fit.
            control = control.w(width.any());
            if width.fixed().is_some() {
                control = control.min_w(width.any()).flex_shrink_0();
            } else if width.definite().is_some() {
                control = control.min_w_0();
            }
        }
        self.pass_to(control)
    }

    /// Lets `outer`, the box of a control or a box around that one, grow as the control asks.
    pub(super) fn pass_to(self, outer: impl Styled + IntoElement + 'static) -> AnyElement {
        if !self.grow {
            return outer.into_any_element();
        }
        if self.width.is_some() {
            grown(FromWidth(outer.min_w_0()), true).into_any_element()
        } else {
            grown(outer.min_w_0(), false).into_any_element()
        }
    }

    /// Call it when the view of a control is made, so that [`made`](Self::made) finds it.
    pub(super) fn announce(self) {
        MADE.set(Some(self));
    }

    /// Makes the view of `child`, and gives the size it asks for if it is a control itself.
    pub(super) fn made(child: impl View) -> (AnyView, Self) {
        MADE.take();
        let child = child.view();
        (child, MADE.take().unwrap_or_default())
    }
}

/// A box that grows from its own width, as with CSS `flex-grow`. `grown` alone would start it at
/// nothing and share the whole row.
struct FromWidth<E>(E);

impl<E: Styled> Styled for FromWidth<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl<E: Styled + IntoElement> IntoElement for FromWidth<E> {
    type Element = E::Element;

    fn into_element(mut self) -> E::Element {
        self.0.style().flex_basis = Some(gpui::Length::Auto);
        self.0.into_element()
    }
}

/// A widget that needs GPUI's window and context, for example to create an entity.
///
/// `build` runs as a widget of its own: it may call hooks and [`use_native`], and it is run again
/// when a value it reads changes.
pub(super) fn native(build: impl FnOnce(&mut Window, &mut App) -> AnyView + 'static) -> AnyView {
    crate::mount::mount_fn(build)
}

/// Keeps a GPUI handle, such as an entity or a focus handle, for as long as the widget is on the
/// screen: `let focus = use_native(|| cx.focus_handle());`.
#[track_caller]
pub(super) fn use_native<V: Clone + 'static>(init: impl FnOnce() -> V) -> V {
    runtime::slot(Location::caller(), init)
}

/// The colours of a control.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Tone {
    /// The usual button.
    #[default]
    Secondary,
    /// The main action.
    Primary,
    /// An action that destroys something.
    Danger,
    /// No background until the pointer is over it, for icons and rows.
    Plain,
}

impl Tone {
    const ALL: [Self; 4] = [Self::Secondary, Self::Primary, Self::Danger, Self::Plain];
}

/// What is behind a button, if anything, and the colour of its text.
fn colors(theme: Theme, tone: Tone) -> (Option<Color>, Color) {
    match tone {
        Tone::Secondary => (Some(theme.surface), theme.text),
        Tone::Primary => (Some(theme.primary), theme.on_primary),
        Tone::Danger => (Some(theme.danger), theme.on_danger),
        Tone::Plain => (None, theme.text),
    }
}

/// The background of a button with some of its text colour mixed in, which works on light and dark
/// backgrounds.
fn tinted(theme: Theme, tone: Tone, amount: f32) -> Hsla {
    let (background, text) = colors(theme, tone);
    let tint = text.hsla().opacity(amount);
    background.map_or(tint, |color| color.hsla().blend(tint))
}

/// The colours a button of one tone is drawn with.
#[derive(Clone, Copy)]
pub(super) struct Look {
    background: Option<Hsla>,
    text: Hsla,
    border: Option<Hsla>,
    pub(super) hover: Hsla,
    pub(super) active: Hsla,
}

impl Look {
    fn of(theme: Theme, tone: Tone) -> Self {
        let (background, text) = colors(theme, tone);
        Self {
            background: background.map(Color::hsla),
            text: text.hsla(),
            border: (tone == Tone::Secondary).then(|| control_border(theme)),
            hover: hovered(theme, tone),
            active: tinted(theme, tone, 0.16),
        }
    }

    /// The colours of `tone`, mixed once for a theme, as every button of a screen asks for them.
    pub(super) fn new(theme: &Theme, tone: Tone) -> Self {
        /// The looks of one theme, in the order of [`Tone`].
        type Looks = Cell<Option<(Theme, [Look; 4])>>;
        thread_local! {
            static LAST: Looks = const { Cell::new(None) };
        }
        let looks = match LAST.get() {
            Some((of, looks)) if of == *theme => looks,
            _ => {
                let looks = Tone::ALL.map(|tone| Self::of(*theme, tone));
                LAST.set(Some((*theme, looks)));
                looks
            }
        };
        looks[tone as usize]
    }

    /// Writes the look and the centring every button has to `it`. Set sizes after it.
    pub(super) fn dress(&self, it: impl Styled, theme: &Theme, disabled: bool) {
        let mut it = it
            .flex()
            .items_center()
            .justify_center()
            .line_height(relative(1.))
            .flex_none()
            .h(px(control_height(*theme)))
            .gap(px(6.))
            .px(px(12.))
            .rounded(px(theme.radius))
            .border_1()
            .border_color(self.border.unwrap_or_else(gpui::transparent_black))
            .text_color(self.text);
        if let Some(background) = self.background {
            it = it.bg(background);
        }
        if disabled {
            it.opacity(0.5).cursor_not_allowed();
        } else {
            it.cursor_pointer();
        }
    }
}

/// The background of a control under the pointer.
fn hovered(theme: Theme, tone: Tone) -> Hsla {
    // A theme made from `Theme::light()` keeps its light `surface_hover`, also behind light text.
    let (text, behind) = (theme.text, theme.surface_hover);
    let readable = text.contrast(behind, theme.background) >= 4.5;
    match tone {
        Tone::Secondary | Tone::Plain if readable => theme.surface_hover.hsla(),
        _ => tinted(theme, tone, 0.08),
    }
}

/// The look of the control that has the keyboard. Use it as `.focus(focus_ring)` for a control that
/// takes typing, and else with [`keys_ring`].
pub(super) fn focus_ring(style: StyleRefinement) -> StyleRefinement {
    ring(THEME.get(), style)
}

/// Shows the focus ring while the element has the focus and keys are in use.
pub(super) fn keys_ring<E: InteractiveElement>(element: E, window: &Window, cx: &App) -> E {
    if shows_focus(window, cx) {
        element.focus(focus_ring)
    } else {
        element
    }
}

pub(super) fn ring(theme: Theme, style: StyleRefinement) -> StyleRefinement {
    Ring::new(&theme).style(style)
}

/// The focus ring of a control. It is only made into shadows when the keyboard is on the control.
pub(super) struct Ring {
    focus: Color,
    /// Between the ring and the control.
    background: Color,
    /// Shadows of the control itself, which the ring goes on top of.
    under: Vec<BoxShadow>,
}

impl Ring {
    pub(super) fn new(theme: &Theme) -> Self {
        Self::over(theme, Vec::new())
    }

    pub(super) fn over(theme: &Theme, under: Vec<BoxShadow>) -> Self {
        Self {
            focus: theme.focus,
            background: theme.background,
            under,
        }
    }

    pub(super) fn style(mut self, style: StyleRefinement) -> StyleRefinement {
        // Shadows take no room, so nothing moves when the focus does. The last one is on top.
        let ring = |color: Color, width: f32| {
            let mut ring = BoxShadow::new(px(0.), px(0.), color.hsla());
            ring.spread_radius = px(width);
            ring
        };
        self.under.push(ring(self.focus, RING));
        self.under.push(ring(self.background, 2.));
        style.shadow(self.under)
    }
}

/// Keeps a control at its own size, where a column would make it as wide as the column. In a row it
/// stands at the bottom, in line with fields that have their label above. A control with a
/// label that can wrap gives way when the room is short.
pub(super) fn fit(control: impl IntoElement) -> Fit {
    Fit::new(raw(control))
}

/// A field with its label above it. The control must carry the label for screen readers itself.
pub(super) fn field(label: &str, hide_label: bool, control: impl IntoElement) -> Div {
    let field = div().flex().flex_col().min_w(px(200.)).gap(px(4.));
    let field = if hide_label {
        field
    } else {
        let label = visual_text(label).font_weight(FontWeight::MEDIUM);
        field.child(div().flex().child(cover(label)))
    };
    field.child(control)
}

/// The line around a control, at least 3 to 1 against the background, where `border` alone is for
/// lines that only separate.
fn control_border(theme: Theme) -> Hsla {
    theme
        .border
        .hsla()
        .blend(theme.muted_text.hsla().opacity(0.6))
}

/// The backgrounds of a control without its own colour: under the pointer, and while pressed.
fn tints() -> (Hsla, Hsla) {
    let theme = THEME.get();
    let surface = theme.surface.hsla();
    (surface, surface.blend(theme.text.hsla().opacity(0.08)))
}

/// The frame around something to type in or choose from.
pub(super) fn field_box(disabled: bool) -> Div {
    let theme = THEME.get();
    let field = div()
        .flex()
        .items_center()
        .min_h(px(control_height(theme)))
        .px(px(8.))
        .rounded(px(theme.radius))
        .border_1()
        .border_color(control_border(theme))
        .bg(theme.background.hsla());
    if disabled {
        field.opacity(0.5).cursor_not_allowed()
    } else {
        field
    }
}

/// The frame of something above the page: a dialog, a list of options or a message.
pub(super) fn panel() -> Div {
    let theme = THEME.get();
    div()
        .flex()
        .flex_col()
        .rounded(px(theme.radius * 1.5))
        .border_1()
        .border_color(theme.border.hsla())
        .bg(theme.background.hsla())
        .text_color(theme.text.hsla())
        .shadow_lg()
}

/// A thin, rounded thumb close to the edge, a little wider under the pointer.
pub(super) fn thin_scrollbar(styles: ScrollbarStyles) -> ScrollbarStyles {
    styles
        .track(|track| track.width(px(ROOM)))
        .thumb(|thumb| thumb.width(px(4.)).inset(px(2.)).radius(px(2.)))
        .thumb_hover(|thumb| thumb.width(px(6.)).inset(px(1.)).radius(px(3.)))
        .thumb_active(|thumb| thumb.width(px(6.)).inset(px(1.)).radius(px(3.)))
}

/// The thin scrollbar over one axis of what `handle` scrolls.
pub(super) fn scroll_bar(
    axis: ScrollbarAxis,
    handle: &(impl ScrollbarHandle + Clone),
) -> Scrollbar {
    Scrollbar::new(handle)
        .axis(axis)
        .mode(ScrollbarMode::Always)
        .styles(thin_scrollbar)
}

/// Stops the wheel from also moving what is around `area` once it has moved `area`, which `moved`
/// tells. At its end the wheel goes on to what is around.
pub(super) fn keep_wheel<E: InteractiveElement>(area: E, moved: impl Fn() -> bool + 'static) -> E {
    area.on_scroll(move |_, _, cx| {
        if moved() {
            cx.stop_propagation();
        }
    })
}

/// Keeps the keys that scroll inside `area`: what is around it does not get those that nothing in
/// `area` used. For what covers the page, and for a field, where they belong to the text.
pub(super) fn keep_scroll_keys<E: InteractiveElement>(area: E) -> E {
    const KEYS: [&str; 8] = [
        "up", "down", "left", "right", "pageup", "pagedown", "home", "end",
    ];
    area.on_key_down(|event, _, cx| {
        if KEYS.contains(&event.keystroke.key.as_str()) {
            cx.stop_propagation();
        }
    })
}

/// Scrolls `element` to a control in it when the keyboard moves there.
pub(super) fn keep_in_view<E: InteractiveElement>(
    element: E,
    handle: impl ScrollbarHandle,
    axis: ScrollbarAxis,
) -> E {
    Scrollbar::bind_scroll_parent(element, Rc::new(Roomy(handle)), axis)
}

/// A scroll position that goes a little further when it brings a control into view, so that the
/// focus ring of the control comes into view too.
struct Roomy<H>(H);

impl<H: ScrollbarHandle> ScrollbarHandle for Roomy<H> {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.0.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.0.offset()
    }

    fn set_offset(&self, mut offset: Point<Pixels>) {
        let (now, content) = (self.0.offset(), self.0.content_size());
        let view = self.0.viewport_bounds().size;
        let max = point(
            (content.width - view.width).max(px(0.)),
            (content.height - view.height).max(px(0.)),
        );
        let further = |to: Pixels, from: Pixels, max: Pixels| {
            if to == from {
                return to;
            }
            let room = if to < from { -RING } else { RING };
            (to + px(room)).clamp(-max, px(0.))
        };
        offset.x = further(offset.x, now.x, max.x);
        offset.y = further(offset.y, now.y, max.y);
        self.0.set_offset(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        self.0.content_size()
    }
}

/// The height of a line of text beside a mark, so that a mark stands level with the first line.
const MARKED_LINE: f32 = 20.;

/// The look shared by controls that are a small mark followed by their text. A text that does not
/// fit on one line wraps and makes the control taller; the mark stays level with the first line.
pub(super) fn marked<Control>(control: Control, disabled: bool) -> Control
where
    Control: Styled + StatefulInteractiveElement,
{
    let theme = THEME.get();
    let (height, line) = (control_height(theme), scaled(MARKED_LINE, theme));
    let control = control
        .flex()
        .items_start()
        .gap(px(8.))
        .min_w_0()
        .min_h(px(height))
        .py(px((height - line) / 2.))
        .line_height(px(line))
        // Room around the mark for the hover look, without moving it.
        .px(px(4.))
        .mx(px(-4.))
        .rounded(px(theme.radius));
    if disabled {
        control.opacity(0.5).cursor_not_allowed()
    } else {
        tinted_by_pointer(control)
    }
}

/// Tints a control under the pointer and while pressed. GPUI does it, also after the pointer left
/// the window, so then it gets nothing to do.
pub(super) fn tinted_by_pointer<Control>(control: Control) -> Control
where
    Control: Styled + StatefulInteractiveElement,
{
    let (hovered, pressed) = tints();
    let control = control.cursor_pointer().active(|style| style.bg(pressed));
    if inside() {
        control.hover(|style| style.bg(hovered))
    } else {
        control
    }
}

/// The frame of a mark, level with the first line of the text beside it: filled with the main
/// colour while it is on.
pub(super) fn mark(on: bool) -> Div {
    let theme = THEME.get();
    let (fill, line): (Color, Color) = if on {
        (theme.primary, theme.primary)
    } else {
        (theme.background, theme.muted_text)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .mt(px((scaled(MARKED_LINE, theme) - 16.) / 2.))
        .size(px(16.))
        .border_1()
        .border_color(line.hsla())
        .bg(fill.hsla())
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

/// Shows the focus ring while `on`, for a control whose own focus is not what counts.
pub(super) fn ring_if<E: Styled>(mut element: E, on: bool) -> E {
    if on {
        let style = element.style();
        *style = focus_ring(mem::take(style));
    }
    element
}

/// Makes a press on `area` close what is open and do nothing else. Nothing under `area` can be
/// pointed at or scrolled.
pub(super) fn click_away(
    area: Div,
    close: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
) -> Div {
    area.occlude().on_any_mouse_down(move |event, window, cx| {
        cx.stop_propagation();
        window.prevent_default();
        close(event, window, cx);
    })
}

/// Text that tests can find and screen readers skip, for a control that carries the text itself.
/// It wraps when its parent is narrower than the text, where the text alone would not give way.
pub(super) fn visual_text(text: impl Into<SharedString>) -> Div {
    let text = text.into();
    div().min_w_0().child(text.clone().test_text(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hover_colour_that_hides_the_text_gives_way_to_a_tint() {
        let dark = Theme {
            background: 0x111111.into(),
            surface: 0x222222.into(),
            text: 0xf0f0f0.into(),
            ..Theme::light()
        };
        let tint = dark.text.hsla().opacity(0.08);
        let secondary = hovered(dark, Tone::Secondary);
        assert_eq!(secondary, dark.surface.hsla().blend(tint));
        assert_eq!(hovered(dark, Tone::Plain), tint);
        let light = Theme::light();
        assert_eq!(hovered(light, Tone::Secondary), light.surface_hover.hsla());
    }
}
