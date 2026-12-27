//! Fields to type in.

use super::{
    cover::cover,
    layout::grown,
    shared::{field, field_box, keep_scroll_keys, native, ring_if, use_native, visual_text},
};
use crate::{AnyView, Bind, Callback, IntoText, Length, Read, THEME, View, raw};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, EntityInputHandler, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Role, StatefulInteractiveElement, Styled,
    Window, px,
};
use gpui_base::{
    A11yDisabledExt, TestSupportExt,
    input::{
        IndentInline, InputAccessibility, InputBaseState, InputEvent, InputModeKind, InputState,
        OutdentInline, TextareaState,
    },
};
use std::{cell::RefCell, rc::Rc};

/// How wide a field is, as `.width()` and `.grow()` ask.
#[derive(Clone, Copy, Default)]
pub(super) struct Extent {
    pub(super) width: Option<Length>,
    pub(super) grow: bool,
}

impl Extent {
    /// Puts the size on the outer box of a field.
    pub(super) fn apply<E>(self, mut field: E) -> AnyElement
    where
        E: Styled + IntoElement + 'static,
    {
        if let Some(width) = self.width {
            let width = width.pixels();
            // Also narrower than a field is by itself.
            field = field.w(width).min_w(width).flex_shrink_0();
        }
        if self.grow {
            grown(field.min_w_0(), self.width.is_some()).into_any_element()
        } else {
            field.into_any_element()
        }
    }
}

/// A field for one line of text. The label is shown above it.
pub fn text_field<Kind>(label: impl IntoText<Kind>, value: impl Into<Bind<String>>) -> TextField {
    TextField {
        label: label.into_text(),
        value: value.into(),
        placeholder: String::new(),
        password: false,
        hide_label: false,
        disabled: false,
        on_submit: Callback::default(),
        extent: Extent::default(),
    }
}

/// Made with [`text_field`].
#[must_use = "a field is only drawn when it is returned or placed inside another widget"]
pub struct TextField {
    label: String,
    value: Bind<String>,
    placeholder: String,
    password: bool,
    hide_label: bool,
    disabled: bool,
    on_submit: Callback,
    extent: Extent,
}

impl TextField {
    /// An example, shown while the field is empty.
    pub fn placeholder<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.placeholder = text.into_text();
        self
    }

    /// Hides what is typed.
    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }

    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.hide_label = true;
        self
    }

    /// Sets the width, which a parent then does not shrink.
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
        self.disabled = disabled;
        self
    }

    /// Runs `f` on Enter.
    pub fn on_submit(mut self, f: impl Fn() + 'static) -> Self {
        self.on_submit = Callback::new(move |()| f());
        self
    }
}

impl View for TextField {
    fn view(self) -> AnyView {
        native(move |window, cx| {
            let editor = use_native(|| cx.new(|cx| InputState::new(window, cx)));
            if editor.read(cx).presentation().is_masked() != self.password {
                editor.update(cx, |editor, cx| {
                    editor.set_masked(self.password, window, cx);
                });
            }
            let field = InputBody {
                label: self.label,
                value: self.value,
                placeholder: self.placeholder,
                lines: Lines::One,
                password: self.password,
                hide_label: self.hide_label,
                disabled: self.disabled,
                on_submit: self.on_submit,
            };
            field.build_sized(self.extent, &editor, window, cx)
        })
    }
}

/// A field for several lines of text. The label is shown above it.
pub fn text_area<Kind>(label: impl IntoText<Kind>, value: impl Into<Bind<String>>) -> TextArea {
    TextArea {
        label: label.into_text(),
        value: value.into(),
        placeholder: String::new(),
        rows: 3,
        hide_label: false,
        disabled: false,
        extent: Extent::default(),
    }
}

/// Made with [`text_area`].
#[must_use = "a field is only drawn when it is returned or placed inside another widget"]
pub struct TextArea {
    label: String,
    value: Bind<String>,
    placeholder: String,
    rows: usize,
    hide_label: bool,
    disabled: bool,
    extent: Extent,
}

impl TextArea {
    /// An example, shown while the field is empty.
    pub fn placeholder<Kind>(mut self, text: impl IntoText<Kind>) -> Self {
        self.placeholder = text.into_text();
        self
    }

    /// The height in lines of text. The default is 3.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self
    }

    /// Keeps the label for screen readers only.
    pub fn hide_label(mut self) -> Self {
        self.hide_label = true;
        self
    }

    /// Sets the width, which a parent then does not shrink.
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
        self.disabled = disabled;
        self
    }
}

impl View for TextArea {
    fn view(self) -> AnyView {
        native(move |window, cx| {
            let editor = use_native(|| cx.new(|cx| TextareaState::new(window, cx)));
            let lines = window.line_height() * self.rows.max(1);
            let height = lines + 2. * (AREA_PADDING + px(1.));
            let field = InputBody {
                label: self.label,
                value: self.value,
                placeholder: self.placeholder,
                lines: Lines::Many(height),
                password: false,
                hide_label: self.hide_label,
                disabled: self.disabled,
                on_submit: Callback::default(),
            };
            field.build_sized(self.extent, &editor, window, cx)
        })
    }
}

/// Above and below the text of a `text_area`.
const AREA_PADDING: Pixels = px(5.);

/// Whether a field takes one line of text or several.
#[derive(Clone, Copy)]
enum Lines {
    One,
    /// Several, in a field with this outer height.
    Many(Pixels),
}

/// What both fields have in common.
struct InputBody {
    label: String,
    value: Bind<String>,
    placeholder: String,
    lines: Lines,
    password: bool,
    hide_label: bool,
    disabled: bool,
    on_submit: Callback,
}

impl InputBody {
    fn role(&self) -> Role {
        match self.lines {
            Lines::Many(_) => Role::MultilineTextInput,
            Lines::One if self.password => Role::PasswordInput,
            Lines::One => Role::TextInput,
        }
    }

    /// For the tests below, which size nothing.
    #[cfg(test)]
    fn build<M: InputModeKind>(
        self,
        editor: &Entity<InputBaseState<M>>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyView {
        self.build_sized(Extent::default(), editor, window, cx)
    }

    fn build_sized<M: InputModeKind>(
        self,
        extent: Extent,
        editor: &Entity<InputBaseState<M>>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyView {
        sync_with_editor(&self.value, &self.on_submit, editor, window, cx);
        if self.disabled {
            return self.build_disabled(extent, editor, cx);
        }

        let role = self.role();
        editor.update(cx, |editor, cx| {
            if *editor.presentation().placeholder() != self.placeholder {
                editor.set_placeholder(self.placeholder.clone(), window, cx);
            }
            editor.set_accessibility(
                InputAccessibility::new(Some(role))
                    .with_label(Some(self.label.clone().into()))
                    .with_placeholder(Some(self.placeholder.clone().into()))
                    .with_value_exposed(!self.password),
            );
        });

        let mut frame = self.frame().cursor_text().child(editor.clone());
        let focused = editor
            .read(cx)
            .presentation()
            .focus_handle()
            .is_focused(window);
        frame = ring_if(frame, focused);
        if matches!(self.lines, Lines::Many(_)) {
            frame = tab_leaves(frame);
        }

        let editor = editor.clone();
        let field = field(&self.label, self.hide_label, frame);
        let field =
            keep_scroll_keys(field).on_mouse_down(MouseButton::Left, move |_, window, cx| {
                // A click on the text itself has already been handled.
                if !window.default_prevented() {
                    editor.update(cx, |editor, cx| editor.focus(window, cx));
                    window.prevent_default();
                }
            });
        raw(cover(extent.apply(field)))
    }

    /// The editor cannot be skipped by Tab or tell screen readers that it is disabled, so a
    /// disabled field only shows the text.
    fn build_disabled<M: InputModeKind>(
        self,
        extent: Extent,
        editor: &Entity<InputBaseState<M>>,
        cx: &App,
    ) -> AnyView {
        let value = editor.read(cx).value().to_string();
        let mut shown = if value.is_empty() {
            visual_text(&self.placeholder).text_color(THEME.get().muted_text.hsla())
        } else if self.password {
            visual_text(&"•".repeat(value.chars().count()))
        } else {
            visual_text(&value)
        };
        let mut frame = self
            .frame()
            .id("field")
            .role(self.role())
            .aria_label(self.label.clone())
            .aria_placeholder(self.placeholder.clone());
        if !self.password {
            frame = frame.aria_value(value);
        }
        if matches!(self.lines, Lines::Many(_)) {
            shown = shown.w_full();
        } else {
            shown = shown.whitespace_nowrap();
            frame = frame.overflow_hidden();
        }
        let frame = frame.test_support().child(shown).a11y_disabled(true);
        let field = field(&self.label, self.hide_label, frame);
        raw(cover(extent.apply(field)))
    }

    fn frame(&self) -> Div {
        let mut frame = field_box(false).flex_none();
        if self.disabled {
            // Not faded as other disabled controls are: a faded value looks like a placeholder.
            frame = frame.bg(THEME.get().surface.hsla()).cursor_not_allowed();
        }
        match self.lines {
            // It cannot be scrolled by keyboard, so it grows to show all of its text.
            Lines::Many(height) if self.disabled => {
                frame.items_start().min_h(height).py(AREA_PADDING)
            }
            Lines::Many(height) => frame.items_start().h(height).py(AREA_PADDING),
            Lines::One => frame,
        }
    }
}

/// Connects the editor of a field with its bound value and with what runs on Enter.
fn sync_with_editor<M: InputModeKind>(
    value: &Bind<String>,
    on_submit: &Callback,
    editor: &Entity<InputBaseState<M>>,
    window: &mut Window,
    cx: &mut App,
) {
    let sync = use_native(|| {
        Rc::new(RefCell::new(Mirror {
            bind: value.clone(),
            on_submit: Callback::default(),
            bound: String::new(),
            typed: String::new(),
        }))
    });
    {
        let mut sync = sync.borrow_mut();
        sync.bind = value.clone();
        sync.on_submit = on_submit.clone();
    }
    use_native(|| {
        let sync = sync.clone();
        let react = move |editor: Entity<_>, event: &_, window: &mut Window, cx: &mut App| {
            match event {
                InputEvent::Change => typed(&sync, &editor, cx),
                InputEvent::PressEnter { .. } => {
                    let on_submit = sync.borrow().on_submit.clone();
                    on_submit.call(());
                    // An input method can insert text before the next drawing, which must not
                    // bring back what `on_submit` cleared. Drawing now shows the bound value
                    // only if the field is still there: `on_submit` may have removed what the
                    // field is bound to.
                    window.draw(cx).clear(cx);
                }
                InputEvent::Focus | InputEvent::Blur => {}
            }
        };
        Rc::new(window.subscribe(editor, cx, react))
    });
    show_bound(&sync, editor, window, cx);
}

/// Lets Tab leave a field of several lines, where the editor would indent and keep the keyboard.
fn tab_leaves(frame: Div) -> Div {
    frame
        .capture_action(|_: &IndentInline, window, cx| move_focus("root::Tab", window, cx))
        .capture_action(|_: &OutdentInline, window, cx| {
            move_focus("root::TabPrev", window, cx);
        })
}

fn move_focus(action: &str, window: &mut Window, cx: &mut App) {
    cx.stop_propagation();
    let action = cx
        .build_action(action, None)
        .expect("`gpui-base` moves the focus with this action");
    window.dispatch_action(action, cx);
}

/// Keeps the bound value and the text of the editor the same.
///
/// Each side is compared with what it was when they last agreed. So the bound value only replaces
/// the text if someone else changed it, and never because a drawing came between two keys or
/// during the composition of a letter, which the editor does not report until it is complete.
struct Mirror {
    bind: Bind<String>,
    on_submit: Callback,
    bound: String,
    /// Not always equal to `bound`: a field for one line leaves out line breaks.
    typed: String,
}

/// The editor changed: passes its text to the bound value.
fn typed<M: InputModeKind>(sync: &RefCell<Mirror>, editor: &Entity<InputBaseState<M>>, cx: &App) {
    let text = editor.read(cx).value().to_string();
    let bind = {
        let mut sync = sync.borrow_mut();
        if sync.typed == text {
            return;
        }
        sync.typed.clone_from(&text);
        sync.bound.clone_from(&text);
        sync.bind.clone()
    };
    bind.set(text);
}

/// Passes the bound value to the editor, if it changed.
fn show_bound<M: InputModeKind>(
    sync: &RefCell<Mirror>,
    editor: &Entity<InputBaseState<M>>,
    window: &mut Window,
    cx: &mut App,
) {
    let bind = sync.borrow().bind.clone();
    let value = bind.get();
    if sync.borrow().bound == value {
        return;
    }
    let typed = editor.update(cx, |editor, cx| {
        replace_text(editor, &value, window, cx);
        editor.value().to_string()
    });
    let mut sync = sync.borrow_mut();
    sync.bound = value;
    sync.typed = typed;
}

fn replace_text<M: InputModeKind>(
    editor: &mut InputBaseState<M>,
    new: &str,
    window: &mut Window,
    cx: &mut Context<InputBaseState<M>>,
) {
    let old = editor.value();
    if old == new {
        return;
    }
    if !editor.presentation().focus_handle().is_focused(window) {
        // Starts over, also with undo: the field may show another record now.
        editor.set_value(new.to_string(), window, cx);
        return;
    }

    // Someone is typing here. Changing only what is different keeps their place and undo.
    let caret = moved_caret(&old, new, editor.cursor());
    let start = common_start(old.chars(), new.chars());
    let (old_rest, new_rest) = (&old[start..], &new[start..]);
    let end = common_start(old_rest.chars().rev(), new_rest.chars().rev());
    let utf16 = |text: &str| text.encode_utf16().count();
    let first = utf16(&old[..start]);
    let last = first + utf16(&old_rest[..old_rest.len() - end]);
    let changed = &new_rest[..new_rest.len() - end];
    editor.replace_text_in_range(Some(first..last), changed, window, cx);
    if editor.cursor() != caret {
        editor.set_selected_range(caret..caret, cx);
    }
}

/// How many bytes are the same at the start.
fn common_start(a: impl Iterator<Item = char>, b: impl Iterator<Item = char>) -> usize {
    a.zip(b)
        .take_while(|(a, b)| a == b)
        .map(|(letter, _)| letter.len_utf8())
        .sum()
}

/// Where the caret belongs after a text was changed from outside: before the same text, else
/// after the same text. The editor rounds it down to a whole letter.
fn moved_caret(old: &str, new: &str, caret: usize) -> usize {
    let (before, after) = old.split_at(caret);
    if new.ends_with(after) {
        new.len() - after.len()
    } else if new.starts_with(before) {
        caret
    } else {
        caret.min(new.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Atom, Write, atom, testing};
    use gpui::{Keystroke, VisualContext};

    static NAME: Atom<String> = atom(String::new);
    static OTHER: Atom<u32> = atom(|| 0);

    thread_local! {
        static EDITOR: RefCell<Option<Entity<InputState>>> = const { RefCell::new(None) };
    }

    // Bug: text that an input method inserts right after Enter brings back what was submitted.
    #[test]
    fn an_input_method_after_submit_does_not_bring_the_text_back() {
        fn page() -> AnyView {
            native(|window, cx| {
                let editor = use_native(|| cx.new(|cx| InputState::new(window, cx)));
                EDITOR.set(Some(editor.clone()));
                let field = InputBody {
                    label: "Name".into(),
                    value: (&NAME).into(),
                    placeholder: String::new(),
                    lines: Lines::One,
                    password: false,
                    hide_label: false,
                    disabled: false,
                    on_submit: Callback::new(|()| NAME.set(String::new())),
                };
                field.build(&editor, window, cx)
            })
        }
        let mut app = testing::open(page);
        app.click("Name");
        app.type_text("a");
        let editor = EDITOR.take().unwrap();
        // Deferred from the same event, the insert comes before any drawing that the event alone
        // would lead to.
        app.context().update(|window, cx| {
            window.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            window.defer(cx, move |window, cx| {
                editor.update(cx, |editor, cx| {
                    editor.replace_text_in_range(None, "x", window, cx);
                });
            });
        });
        app.change(|| assert_eq!(NAME.get(), "x"));
    }

    // In here because only the operating system can start a composition, not `testing`.
    // Bug: a drawing during composition removes the letters that are not final yet.
    #[test]
    fn a_drawing_does_not_interrupt_an_input_method() {
        fn page() -> AnyView {
            native(|window, cx| {
                let _ = OTHER.get();
                let editor = use_native(|| cx.new(|cx| InputState::new(window, cx)));
                EDITOR.set(Some(editor.clone()));
                let field = InputBody {
                    label: "Name".into(),
                    value: (&NAME).into(),
                    placeholder: String::new(),
                    lines: Lines::One,
                    password: false,
                    hide_label: false,
                    disabled: false,
                    on_submit: Callback::default(),
                };
                field.build(&editor, window, cx)
            })
        }
        let mut app = testing::open(page);
        app.click("Name");
        let editor = EDITOR.take().unwrap();
        app.context()
            .update_window_entity(&editor, |editor, window, cx| {
                editor.replace_and_mark_text_in_range(None, "か", None, window, cx);
            });
        app.change(|| OTHER.set(1));
        assert_eq!(app.get("Name").value.as_deref(), Some("か"));

        app.context()
            .update_window_entity(&editor, |editor, window, cx| {
                editor.replace_text_in_range(None, "蚊", window, cx);
            });
        app.change(|| assert_eq!(NAME.get(), "蚊"));
    }
}
