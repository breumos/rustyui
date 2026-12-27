//! Sizes of controls, hidden labels and the text size of the theme.

use rustyui::{prelude::*, testing};

static NAME: Atom<String> = atom(String::new);
static PICK: Atom<u32> = atom(|| 1);
static DONE: Atom<bool> = atom(|| false);

// Bug: the size lands on the box around a control and the control keeps its own, or a field stays
// at the width it has by itself.
#[test]
fn width_and_grow_size_the_control_itself() {
    fn page() -> impl View {
        column((
            button("Fixed").width(120),
            row((button("Left").grow(), button("Right").grow())).gap(8),
            text_field("Name", &NAME).width(120),
            select("Pick", &PICK, [(1, "One")]).width(120),
        ))
        .width(408)
    }
    let mut app = testing::open(page);
    let mut width = |name| f32::from(app.bounds(name).size.width);
    assert_eq!(width("Fixed"), 120.);
    assert_eq!((width("Left"), width("Right")), (200., 200.));
    assert_eq!(width("Pick"), 120.);
    assert!(width("Name") <= 120., "the field is {}", width("Name"));
}

// Bug: hiding the label also takes the name from screen readers.
#[test]
fn a_hidden_label_still_names_the_control() {
    fn page() -> impl View {
        column((
            checkbox("Done", &DONE).hide_label(),
            switch("Sound", &DONE).hide_label(),
        ))
    }
    let mut app = testing::open(page);
    assert!(!app.sees("Done") && !app.sees("Sound"));
    app.click("Done");
    app.change(|| assert!(DONE.get()));
    app.click("Sound");
    app.change(|| assert!(!DONE.get()));
}

// Bug: the window keeps the text size it started with.
#[test]
fn the_text_size_of_the_theme_applies_when_it_is_set() {
    fn page() -> impl View {
        column(text("Sample"))
    }
    let mut app = testing::open(page);
    let before = app.bounds("Sample").size.height;
    app.change(|| {
        THEME.set(Theme {
            text_size: 28.,
            ..Theme::light()
        });
    });
    let after = app.bounds("Sample").size.height;
    assert!(after > before, "{before:?} then {after:?}");
}
