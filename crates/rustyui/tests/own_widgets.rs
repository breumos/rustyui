//! Widgets that an app writes: props, identity, hooks and the mistakes that stop with a message.

use rustyui::{prelude::*, testing};

// Props

/// A counter that leaves the counting to its parent.
#[widget]
fn stepper(
    value: i32,
    /// How far one press goes.
    #[prop(default = 1)]
    step: i32,
    #[prop] on_change: Callback<i32>,
) -> impl View {
    row((
        button("-").on_press(move || on_change(value - step)),
        text(value),
        button("+").on_press(move || on_change(value + step)),
    ))
}

#[widget]
fn panel(title: String, children: Children, #[prop] subtitle: Option<String>) -> impl View {
    column((text(title), subtitle.map(text), children))
}

#[widget]
fn props_page() -> impl View {
    let n = use_state(10);
    let open = use_state(false);
    let content = (
        stepper(n.get())
            .step(5)
            .on_change(move |value| n.set(value)),
        f!("a string is a child: {n}"),
        text(f!("n={n}")),
        button("more").on_press(move || open.toggle()),
        when(open.get(), || text("details")),
    );
    panel("Billing", content).subtitle("Monthly")
}

#[test]
fn props_children_and_callbacks() {
    let mut app = testing::open(props_page);
    assert!(app.sees("Billing") && app.sees("Monthly"));
    assert!(app.sees("a string is a child: 10"));

    // The second press only counts on from 15 if the callback sees the newest props.
    app.click("+");
    app.click("+");
    app.click("-");
    assert!(app.sees("n=15"));

    assert!(!app.sees("details"));
    app.click("more");
    assert!(app.sees("details") && app.sees("n=15"));
}

#[widget]
fn badge(title: String, #[prop] note: Option<String>, #[prop] tail: String) -> impl View {
    row((text(title), note.map(text), text(tail)))
}

#[widget]
fn badges() -> impl View {
    let n = 3;
    let agreed = use_state(false);
    column((
        badge(("Item ", n)).note(("n", n + 1)).tail("end"),
        badge("Plain").note("x".to_string()),
        checkbox(("Agree ", n), agreed),
    ))
}

#[test]
fn text_props_take_groups() {
    let mut app = testing::open(badges);
    for text in ["Item 3", "n4", "end", "Plain", "x", "Agree 3"] {
        assert!(app.sees(text), "{text}");
    }
}

#[derive(Clone, PartialEq, Default)]
struct SignUp {
    name: String,
    agreed: bool,
}

#[widget]
fn form_page() -> impl View {
    let form = use_state(SignUp::default());
    let summary = form.with(|form| f!("{form.name}/{form.agreed}"));
    column((
        text_field("Name", form.bind(|form| &mut form.name)),
        checkbox("I agree", form.bind(|form| &mut form.agreed)),
        text(summary),
    ))
}

#[test]
fn inputs_bind_to_one_field_of_a_struct() {
    let mut app = testing::open(form_page);
    app.click("Name");
    app.type_text("ann");
    app.click("I agree");
    assert!(app.sees("ann/true"));
}

// Hooks

#[hook]
fn use_counted_toggle(first: bool) -> (State<bool>, impl Fn() + Copy + 'static) {
    let on = use_state(first);
    let count = use_state(0);
    let flip = move || {
        on.toggle();
        count.update(|n| *n += 1);
    };
    (on, flip)
}

#[widget]
fn hooks_page() -> impl View {
    let (a, flip_a) = use_counted_toggle(false);
    let (b, flip_b) = use_counted_toggle(true);
    column((
        button("a").on_press(flip_a),
        button("b").on_press(flip_b),
        text(f!("{a} {b}")),
    ))
}

#[test]
fn a_hook_has_its_own_state_each_time() {
    let mut app = testing::open(hooks_page);
    assert!(app.sees("false true"));
    app.click("a");
    assert!(app.sees("true true"));
    app.click("b");
    assert!(app.sees("true false"));
}

// Identity

#[widget]
fn counter(start: i32) -> impl View {
    let count = use_state(start);
    column((
        text(f!("Count: {count}")),
        button(f!("Add from {start}")).on_press(move || count.update(|n| *n += 1)),
    ))
}

#[widget]
fn counters() -> impl View {
    row((counter(0), counter(10)))
}

#[test]
fn a_widget_used_twice_has_two_states() {
    let mut app = testing::open(counters);
    app.click("Add from 0");
    assert!(app.sees("Count: 1") && app.sees("Count: 10"));
}

#[widget]
fn cell(name: String) -> impl View {
    let count = use_state(0);
    button(f!("{name}:{count}")).on_press(move || count.update(|n| *n += 1))
}

#[widget]
fn reordered_page() -> impl View {
    let reversed = use_state(false);
    let mut names = ["a", "b"];
    if reversed.get() {
        names.reverse();
    }
    column((
        when(reversed.get(), || "banner"),
        cell("tail"),
        each(names, |name| *name, cell),
        button("reverse").on_press(move || reversed.toggle()),
    ))
}

#[test]
fn state_follows_a_widget_when_its_siblings_change() {
    let mut app = testing::open(reordered_page);
    app.click("a:0");
    app.click("tail:0");
    app.click("reverse");
    assert!(app.sees("banner"));
    assert!(app.sees("a:1") && app.sees("b:0") && app.sees("tail:1"));
}

// Plain functions

fn price_tag(name: &str, price: i32) -> impl View {
    row((text(name), text(("$", price))))
}

#[widget]
fn menu_page() -> impl View {
    column((price_tag("Tea", 3), price_tag("Cake", 5)))
}

#[test]
fn a_plain_function_is_a_widget() {
    let mut app = testing::open(menu_page);
    assert!(app.sees("Tea") && app.sees("$3") && app.sees("Cake") && app.sees("$5"));
}

fn plain_counter() -> impl View {
    let count = use_state(0);
    column((
        text(f!("Count: {count}")),
        button("Add").on_press(move || count.update(|n| *n += 1)),
    ))
}

#[test]
fn a_plain_function_with_state_works_as_the_root() {
    let mut app = testing::open(plain_counter);
    app.click("Add");
    assert!(app.sees("Count: 1"));
}

#[widget]
fn plain_counter_once() -> impl View {
    column(plain_counter())
}

#[test]
fn a_plain_function_with_state_works_once() {
    let mut app = testing::open(plain_counter_once);
    app.click("Add");
    assert!(app.sees("Count: 1"));
}

#[widget]
fn plain_counter_twice() -> impl View {
    column((plain_counter(), plain_counter()))
}

#[test]
#[should_panic(expected = "add #[widget] above that function")]
fn a_plain_function_with_state_used_twice_names_the_fix() {
    testing::open(plain_counter_twice);
}

// Other mistakes

#[widget]
fn state_in_a_loop() -> impl View {
    for _ in 0..2 {
        use_state(0);
    }
    "never drawn"
}

#[test]
#[should_panic(expected = "make each item its own #[widget]")]
fn state_in_a_loop_names_the_fix() {
    testing::open(state_in_a_loop);
}

#[widget]
fn writes_while_drawing() -> impl View {
    let n = use_state(0);
    n.set(1);
    "never drawn"
}

#[test]
#[should_panic(expected = "state changed while building the screen")]
fn a_write_while_drawing_names_the_fix() {
    testing::open(writes_while_drawing);
}

#[widget]
fn writes_in_a_memo() -> impl View {
    let n = use_state(0);
    use_memo(n, |n| n.set(1));
    "never drawn"
}

#[test]
#[should_panic(expected = "state changed while building the screen")]
fn a_write_in_a_memo_names_the_fix() {
    testing::open(writes_in_a_memo);
}
