//! Runs an app without a screen, for tests. Needs the `testing` feature.
//!
//! Things on the screen are found by their name: the text of a button, the label of a field.
//!
//! Each test thread has its own app and its own atoms. So unlike in a real app, using an atom from
//! a thread that the test starts does not stop with a message: it changes a copy.
//!
//! ```
//! use rustyui::{prelude::*, testing};
//!
//! #[widget]
//! fn counter() -> impl View {
//!     let count = use_state(0);
//!     column((
//!         text(f!("Count: {count}")),
//!         button("Add").on_press(move || count.update(|n| *n += 1)),
//!     ))
//! }
//!
//! let mut app = testing::open(counter);
//! app.click("Add");
//! assert!(app.sees("Count: 1"));
//! assert_eq!(app.get("Add").to_string(), r#"Button "Add" focused"#);
//! ```

use crate::{View, app, runtime};
use gpui::{
    Bounds, InputEvent, KeyUpEvent, Keystroke, Modifiers, Pixels, ScrollDelta, ScrollEvent,
    TestAppContext, VisualContext, VisualTestContext, private::serde_json::Value, px, size,
};
use gpui_base::test_support::{self, ElementSnapshot};
use std::{collections::HashMap, fmt, time::Duration};

/// Opens an app in a window that nobody sees, 900 by 640 pixels.
pub fn open<V: View + 'static>(root: fn() -> V) -> TestApp {
    let (width, height) = app::DEFAULT_SIZE;
    open_sized(root, width, height)
}

/// Like [`open`], with a window of another size.
pub fn open_sized<V: View + 'static>(root: fn() -> V, width: f32, height: f32) -> TestApp {
    let mut app = TestAppContext::single();
    app.update(app::set_up);
    let window = app.open_window(size(px(width), px(height)), move |window, cx| {
        app::window_root(root, window, cx)
    });
    let context = VisualTestContext::from_window(window.into(), &app);
    let mut app = TestApp { context };
    app.settle();

    // Screen reader support starts when one connects, and shows from the next drawing on.
    app.context.simulate_accessibility_activation();
    window
        .update(&mut app.context, |_, window, cx| {
            // Focus changes are only reported to a window that is in front.
            window.activate_window();
            cx.notify();
        })
        .expect("the window is open");
    app.settle();
    app
}

/// An open app. Made with [`open`].
///
/// Every action waits until the screen has settled. Timers wait for [`advance`](Self::advance).
pub struct TestApp {
    context: VisualTestContext,
}

impl Drop for TestApp {
    fn drop(&mut self) {
        // A failed test has already said what is wrong.
        if !std::thread::panicking() {
            self.context.quit();
        }
    }
}

impl TestApp {
    /// Clicks the middle of a control or a text. Panics if it is not on the screen.
    #[track_caller]
    pub fn click(&mut self, name: &str) {
        let position = self.bounds(name).center();
        self.context.simulate_click(position, Modifiers::none());
        self.settle();
    }

    /// Clicks a point of the window, for example outside a dialog.
    pub fn click_at(&mut self, x: f32, y: f32) {
        let position = gpui::point(px(x), px(y));
        self.context.simulate_click(position, Modifiers::none());
        self.settle();
    }

    /// Moves the pointer over a control or a text.
    #[track_caller]
    pub fn hover(&mut self, name: &str) {
        let position = self.bounds(name).center();
        self.context
            .simulate_mouse_move(position, None, Modifiers::none());
        self.settle();
    }

    /// Turns the wheel over a control or a text. A positive `down` moves towards the end.
    #[track_caller]
    pub fn scroll(&mut self, over: &str, down: f32) {
        let position = self.bounds(over).center();
        self.context.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(gpui::point(px(0.), px(-down))),
            ..ScrollEvent::default()
        });
        self.settle();
    }

    /// Presses and releases keys, one after the other: `"enter"`, `"shift-tab"`, `"down down"`.
    #[track_caller]
    pub fn press(&mut self, keys: &'static str) {
        for key in keys.split_whitespace() {
            let keystroke = Keystroke::parse(key)
                .unwrap_or_else(|error| panic!("\"{key}\" is not a key: {error}"));
            self.press_keystroke(keystroke);
        }
    }

    /// Types into the field that has the keyboard. Click the field first.
    pub fn type_text(&mut self, text: &str) {
        for letter in text.chars() {
            let key = match letter {
                ' ' => "space".to_string(),
                '\n' => "enter".to_string(),
                _ => letter.to_lowercase().to_string(),
            };
            self.press_keystroke(Keystroke {
                modifiers: Modifiers {
                    shift: letter.is_uppercase(),
                    ..Modifiers::none()
                },
                key,
                key_char: Some(letter.to_string()),
            });
        }
    }

    fn press_keystroke(&mut self, keystroke: Keystroke) {
        let window = self.context.window_handle();
        self.context.dispatch_keystroke(window, keystroke.clone());
        self.context.update(|window, cx| {
            window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
        });
        self.settle();
    }

    /// Lets time pass, for timers, tooltips, messages and motion. What moves is drawn once, where
    /// it is when the time is over.
    pub fn advance(&mut self, time: Duration) {
        self.context.executor().advance_clock(time);
        self.settle();
        // There is no screen here that asks for a frame.
        self.context.cx.update(|cx| {
            for window in cx.windows() {
                // One that was drawn before can have closed it.
                window
                    .update(cx, |_, window, cx| window.simulate_next_frame(cx))
                    .ok();
            }
        });
        self.settle();
    }

    /// Runs code as an event would, such as `app.change(|| THEME.set(Theme::dark()))`.
    pub fn change(&mut self, event: impl FnOnce()) {
        self.context.update(|_, _| event());
        self.settle();
    }

    fn settle(&mut self) {
        // Drawing can start work, such as effects, that needs one more drawing.
        for _ in 0..3 {
            self.context.run_until_parked();
        }
    }

    /// Whether this exact text can be seen on the screen.
    pub fn sees(&mut self, text: &str) -> bool {
        self.texts().iter().any(|(seen, _)| seen == text)
    }

    /// The entry with this name for screen readers. Panics if there is none.
    #[track_caller]
    pub fn get(&mut self, name: &str) -> Entry {
        self.find(name)
            .unwrap_or_else(|| panic!("screen readers find no \"{name}\". {}", self.overview()))
    }

    /// The first entry with this name for screen readers, controls first.
    pub fn find(&mut self, name: &str) -> Option<Entry> {
        let mut named: Vec<_> = self.tree();
        named.retain(|entry| entry.name == name);
        named.sort_by_key(|entry| !is_control(&entry.role));
        named.into_iter().next()
    }

    /// The entry that has the keyboard.
    pub fn focused(&mut self) -> Option<Entry> {
        self.tree().into_iter().find(|entry| entry.focused)
    }

    /// The name of the entry that has the keyboard.
    pub fn focused_name(&mut self) -> Option<String> {
        self.focused().map(|entry| entry.name)
    }

    /// Everything a screen reader can find, in reading order.
    pub fn tree(&mut self) -> Vec<Entry> {
        let tree = self
            .context
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("screen reader support is on");
        let tree: Value = gpui::private::serde_json::from_str(&tree).expect("GPUI writes JSON");
        let mut entries = Vec::new();
        collect_entries(&tree, &tree["root"], &mut entries);

        // GPUI's tree does not say what is disabled. `gpui-base` keeps that per element.
        let mut disabled: HashMap<_, Vec<bool>> = HashMap::new();
        for element in self.elements() {
            if let Some(label) = element.label() {
                let key = (role_name(&element), label.to_string());
                let same = disabled.entry(key).or_default();
                same.push(element.disabled() == Some(true));
            }
        }
        for entry in &mut entries {
            if let Some(same) = disabled.get_mut(&(entry.role.clone(), entry.name.clone()))
                && !same.is_empty()
            {
                entry.disabled = same.remove(0);
            }
        }
        entries
    }

    /// Where a control or a text is. Panics if it is not on the screen.
    #[track_caller]
    pub fn bounds(&mut self, name: &str) -> Bounds<Pixels> {
        let mut elements = self.elements();
        elements.retain(|element| element.visible() && element.label() == Some(name));
        elements.sort_by_key(|element| !is_control(&role_name(element)));
        if let Some(element) = elements.first() {
            return element.bounds();
        }
        let text = self.texts().into_iter().find(|(text, _)| text == name);
        match text {
            Some((_, bounds)) => bounds,
            None => panic!("\"{name}\" is not on the screen. {}", self.overview()),
        }
    }

    /// The address the most recently opened link pointed to.
    pub fn opened_url(&mut self) -> Option<String> {
        self.context.opened_url()
    }

    /// GPUI's own test context, for what is not covered here.
    pub fn context(&mut self) -> &mut VisualTestContext {
        &mut self.context
    }

    /// How many values of removed widgets are kept for running tasks that they did not start. Zero
    /// when all tasks are done.
    pub fn values_kept_for_tasks(&self) -> usize {
        runtime::retained_values()
    }

    /// The texts that show, in the order they were drawn.
    fn texts(&mut self) -> Vec<(String, Bounds<Pixels>)> {
        let texts = self.context.update(|window, _| test_support::texts(window));
        texts
            .into_iter()
            .filter(|text| text.visible())
            .map(|text| (text.text().to_string(), text.bounds()))
            .collect()
    }

    /// The elements that `gpui-base` knows, top to bottom and left to right.
    fn elements(&mut self) -> Vec<ElementSnapshot> {
        let mut elements = self
            .context
            .update(|window, _| test_support::snapshots(window));
        elements.sort_by(|a, b| {
            let (a, b) = (a.bounds().origin, b.bounds().origin);
            a.y.partial_cmp(&b.y)
                .and_then(|order| Some(order.then(a.x.partial_cmp(&b.x)?)))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        elements
    }

    /// What is on the screen, for the message of a failed test.
    fn overview(&mut self) -> String {
        let texts: Vec<_> = self.texts().into_iter().map(|(text, _)| text).collect();
        let entries: Vec<_> = self.tree().iter().map(ToString::to_string).collect();
        format!(
            "On the screen: {texts:?}\nFor screen readers:\n  {}",
            entries.join("\n  ")
        )
    }
}

/// What a screen reader finds in one place. As text it reads like `CheckBox "I agree" checked`.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    /// Such as `Button`, `CheckBox`, `Heading`, `TextInput`, or `Label` for a plain text.
    pub role: String,
    /// The label, or the text itself for a plain text.
    pub name: String,
    /// What is typed or chosen in it.
    pub value: Option<String>,
    /// What says more than the name, such as a tooltip.
    pub description: Option<String>,
    /// The example shown while a field is empty.
    pub placeholder: Option<String>,
    /// For checkboxes, switches and radio buttons.
    pub checked: Option<bool>,
    /// For tabs and options.
    pub selected: Option<bool>,
    /// For controls that open something.
    pub expanded: Option<bool>,
    /// The level of a heading.
    pub level: Option<u64>,
    /// Whether it is disabled.
    pub disabled: bool,
    /// Whether it has the keyboard.
    pub focused: bool,
}

impl fmt::Display for Entry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {:?}", self.role, self.name)?;
        if let Some(value) = &self.value {
            write!(formatter, " value {value:?}")?;
        }
        if let Some(level) = self.level {
            write!(formatter, " level {level}")?;
        }
        let states = [
            (self.checked, "checked", "unchecked"),
            (self.selected, "selected", "unselected"),
            (self.expanded, "expanded", "collapsed"),
            (self.disabled.then_some(true), "disabled", ""),
            (self.focused.then_some(true), "focused", ""),
        ];
        for (state, on, off) in states {
            match state {
                Some(true) => write!(formatter, " {on}")?,
                Some(false) => write!(formatter, " {off}")?,
                None => {}
            }
        }
        Ok(())
    }
}

/// Reads GPUI's accessibility tree, parents before children. Nodes without a name are skipped.
fn collect_entries(tree: &Value, id: &Value, entries: &mut Vec<Entry>) {
    let key = match id {
        Value::String(id) => id.clone(),
        id => id.to_string(),
    };
    let node = &tree["nodes"][&key];
    let aria = &node["aria"];
    let text = |name: &str| aria[name].as_str().map(str::to_string);

    let (label, value) = (text("label"), text("value"));
    let is_text = label.is_none();
    if let (Some(role), Some(name)) = (text("role"), label.or_else(|| value.clone())) {
        entries.push(Entry {
            role,
            name,
            value: value.filter(|_| !is_text),
            description: text("description"),
            placeholder: text("placeholder"),
            checked: aria["toggled"].as_str().map(|state| state == "True"),
            selected: aria["selected"].as_bool(),
            expanded: aria["expanded"].as_bool(),
            level: aria["level"].as_u64(),
            disabled: false,
            focused: !tree["gpui_focus"].is_null() && tree["gpui_focus"] == *id,
        });
    }
    for child in node["children"].as_array().into_iter().flatten() {
        collect_entries(tree, child, entries);
    }
}

fn role_name(element: &ElementSnapshot) -> String {
    let role = element.role();
    role.map(|role| format!("{role:?}")).unwrap_or_default()
}

fn is_control(role: &str) -> bool {
    const CONTROLS: [&str; 12] = [
        "Button",
        "CheckBox",
        "ComboBox",
        "Link",
        "ListBoxOption",
        "MenuItem",
        "MultilineTextInput",
        "PasswordInput",
        "RadioButton",
        "Switch",
        "Tab",
        "TextInput",
    ];
    CONTROLS.contains(&role)
}
