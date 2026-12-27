//! Parts that several built-in widgets use.

use super::{
    cover::{Fit, cover},
    layout::grown,
};
use crate::{AnyView, Color, Length, Read, THEME, Theme, View, runtime};
use gpui::{
    A11ySubtreeBuilder, AnyElement, App, AsyncApp, Bounds, BoxShadow, ClickEvent, Div, Element,
    ElementId, FocusHandle, FontWeight, GlobalElementId, Hsla, InspectorElementId,
    InteractiveElement, IntoElement, KeyDownEvent, LayoutId, MouseButton, MouseDownEvent,
    ParentElement, Pixels, Point, Role, SharedString, Size, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, accesskit, div, point, px, relative,
};
use gpui_base::{
    A11yDisabledExt, ObservedElement, Scrollbar, ScrollbarAxis, ScrollbarHandle, ScrollbarMode,
    ScrollbarStyles, TestSupportExt, TestTextExt,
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
            let width = width.pixels();
            // Wins over the least width a field has by itself.
            control = control.w(width).min_w(width).flex_shrink_0();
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

/// The look of a button of `tone` in one value, with the centring every button has. Add sizes to
/// it, then pass it to [`Face`].
pub(super) fn tone_style(theme: Theme, tone: Tone, disabled: bool) -> StyleRefinement {
    let (background, text) = colors(theme, tone);
    let mut style = StyleRefinement::default()
        .flex()
        .items_center()
        .justify_center()
        .line_height(relative(1.))
        .flex_none()
        .h(px(control_height(theme)))
        .gap(px(6.))
        .px(px(12.))
        .rounded(px(theme.radius))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_color(text.hsla());
    if let Some(background) = background {
        style = style.bg(background.hsla());
    }
    if tone == Tone::Secondary {
        style = style.border_color(control_border(theme));
    }
    if disabled {
        style.opacity(0.5).cursor_not_allowed()
    } else {
        style.cursor_pointer()
    }
}

/// The backgrounds of a button of `tone` under the pointer and while pressed.
pub(super) fn tone_pointer(theme: Theme, tone: Tone) -> (StyleRefinement, StyleRefinement) {
    (
        StyleRefinement::default().bg(hovered(theme, tone)),
        StyleRefinement::default().bg(tinted(theme, tone, 0.16)),
    )
}

/// The element a [`Face`] builds: the control with its accessibility state.
type Body = <ObservedElement<Stateful<Div>> as A11yDisabledExt>::Output;

/// What a light button is made of. It is the one `div` a button draws, set up in a single pass
/// instead of through a builder that moves a large value on every call.
pub(super) struct Face {
    pub id: ElementId,
    pub role: Role,
    pub label: SharedString,
    pub disabled: bool,
    /// The whole look, with the sizes and the colours of its tone.
    pub style: StyleRefinement,
    pub hover: Option<StyleRefinement>,
    pub active: Option<StyleRefinement>,
    /// The ring that shows while the keyboard is on the button.
    pub focus: Ring,
    /// A name for children to follow with `group_hover`.
    pub group: Option<SharedString>,
    /// Set when the button is a tab of a bar.
    pub tab: Option<Seat>,
}

/// What makes a button a tab of a bar: the handle that the bar moves the focus with, and where
/// the tab stands.
pub(super) struct Seat {
    pub handle: FocusHandle,
    pub index: usize,
    pub count: usize,
    pub open: bool,
}

impl Face {
    /// The button around `child`. `on_click` is left out of a disabled button.
    pub(super) fn build<F>(self, on_click: Option<F>, child: impl IntoElement) -> Control<Body>
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        let disabled = self.disabled;
        let mut base = div().id(self.id).test_support();
        *base.style() = self.style;
        let mut base = base.role(self.role).aria_label(self.label);
        let mut handle = None;
        if let Some(Seat {
            handle: own,
            index,
            count,
            open,
        }) = self.tab
        {
            base = base
                .aria_selected(open)
                .aria_position_in_set(index)
                .aria_size_of_set(count);
            handle = Some((own, open));
        }
        if let Some(group) = self.group {
            base = base.group(group);
        }
        if disabled {
            base.interactivity()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        } else {
            if let Some(hover) = self.hover {
                base = base.hover(|_| hover);
            }
            if let Some(active) = self.active {
                base = base.active(|_| active);
            }
            if let Some(on_click) = on_click {
                let interactivity = base.interactivity();
                interactivity.on_key_down(claim_enter);
                interactivity.on_click(on_click);
            }
        }
        Control {
            inner: Some(base.child(child).a11y_disabled(disabled)),
            disabled,
            ring: Some(self.focus),
            handle,
        }
    }
}

/// Keeps an unmodified Enter for the button, so a dialog around it does not confirm too.
fn claim_enter(event: &KeyDownEvent, window: &mut Window, _: &mut App) {
    if event.keystroke.key == "enter" && !event.keystroke.modifiers.modified() {
        window.prevent_default();
    }
}

/// A control that can be reached with Tab. It makes its own focus handle, which a plain `div`
/// would only do where tests cannot see it, and takes it away while the control is disabled
/// unless the control has the focus, so Tab can still leave it.
pub(super) struct Control<E> {
    inner: Option<E>,
    disabled: bool,
    ring: Option<Ring>,
    /// The handle the control is given instead of making one, and whether Tab stops at it.
    handle: Option<(FocusHandle, bool)>,
}

impl<E: Element + InteractiveElement> Element for Control<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.as_ref().and_then(Element::id)
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.inner.as_ref().and_then(Element::source_location)
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut inner = self.inner.take().expect("a control is laid out once");
        if let Some(id) = id {
            let (handle, stop) = match self.handle.take() {
                Some(given) => given,
                None => {
                    let handle = window.with_element_state(id, |held: Option<FocusHandle>, _| {
                        let handle = held.unwrap_or_else(|| cx.focus_handle());
                        (handle.clone(), handle)
                    });
                    (handle, true)
                }
            };
            let focused = handle.is_focused(window);
            if !self.disabled || focused {
                inner = inner.track_focus(&handle.tab_index(0).tab_stop(stop && !self.disabled));
            }
            if let Some(ring) = self.ring.take()
                && focused
                && window.last_input_was_keyboard()
            {
                inner = inner.focus_visible(|style| ring.style(style));
            }
        }
        let laid_out = inner.request_layout(id, inspector, window, cx);
        self.inner = Some(inner);
        laid_out
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .as_mut()
            .expect("a control is laid out before it is painted")
            .prepaint(id, inspector, bounds, layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.inner
            .as_mut()
            .expect("a control is laid out before it is painted")
            .paint(id, inspector, bounds, layout, prepaint, window, cx);
    }

    fn a11y_role(&self) -> Option<Role> {
        self.inner.as_ref().and_then(Element::a11y_role)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        if let Some(inner) = &self.inner {
            inner.write_a11y_info(node);
        }
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        if let Some(inner) = &mut self.inner {
            inner.a11y_synthetic_children(prepaint, builder);
        }
    }
}

/// The background of a control under the pointer.
fn hovered(theme: Theme, tone: Tone) -> Hsla {
    // A theme made from `Theme::light()` keeps its light `surface_hover`, also behind light text.
    let readable = theme.text.contrast(theme.surface_hover) >= 4.5;
    match tone {
        Tone::Secondary | Tone::Plain if readable => theme.surface_hover.hsla(),
        _ => tinted(theme, tone, 0.08),
    }
}

/// The look of the control that has the keyboard. Use it as `.focus_visible(focus_ring)`, or as
/// `.focus(focus_ring)` for a control that takes typing.
pub(super) fn focus_ring(style: StyleRefinement) -> StyleRefinement {
    ring(THEME.get(), style)
}

pub(super) fn ring(theme: Theme, style: StyleRefinement) -> StyleRefinement {
    Ring::new(theme).style(style)
}

/// The focus ring of a control. It is only made into shadows when the keyboard is on the control.
pub(super) struct Ring {
    theme: Theme,
    /// Shadows of the control itself, which the ring goes on top of.
    under: Vec<BoxShadow>,
}

impl Ring {
    pub(super) fn new(theme: Theme) -> Self {
        Self::over(theme, Vec::new())
    }

    pub(super) fn over(theme: Theme, under: Vec<BoxShadow>) -> Self {
        Self { theme, under }
    }

    fn style(mut self, style: StyleRefinement) -> StyleRefinement {
        // Shadows take no room, so nothing moves when the focus does. The last one is on top.
        let ring = |color: Color, width: f32| {
            let mut ring = BoxShadow::new(px(0.), px(0.), color.hsla());
            ring.spread_radius = px(width);
            ring
        };
        self.under.push(ring(self.theme.focus, RING));
        self.under.push(ring(self.theme.background, 2.));
        style.shadow(self.under)
    }
}

/// Keeps a control at its own size, where a column would make it as wide as the column. In a row it
/// stands at the bottom, in line with fields that have their label above. A control with a
/// label that can wrap gives way when the room is short.
pub(super) fn fit(control: impl IntoElement) -> Fit {
    Fit::new(control)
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
pub(super) fn tints() -> (Hsla, Hsla) {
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
        let (hovered, pressed) = tints();
        control
            .cursor_pointer()
            .hover(|style| style.bg(hovered))
            .active(|style| style.bg(pressed))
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
