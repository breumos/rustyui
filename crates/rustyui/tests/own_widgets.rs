//! Widgets that an app writes: props, identity, hooks and the mistakes that stop with a message.

use rustyui::{prelude::*, testing};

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

#[widget]
fn busy_child(busy: State<bool>) -> impl View {
    use_effect(busy, |busy| {
        busy.set(true);
        on_cleanup(move || busy.set(false));
    });
    "child"
}

#[widget]
fn busy_parent(_number: usize) -> impl View {
    let busy = use_state(false);
    column((busy_child(busy), text(busy)))
}

#[widget]
fn busy_page() -> impl View {
    let show = use_state(true);
    column((
        button("hide").on_press(move || show.set(false)),
        // GPUI removes widgets in no fixed order, so several make the bad order certain.
        when(show.get(), || column(each(0..20, |n| *n, busy_parent))),
    ))
}

// Bug: the state of the parent was gone before the clean-up of the child ran.
#[test]
fn a_clean_up_can_change_the_state_of_a_parent_that_leaves_too() {
    let mut app = testing::open(busy_page);
    app.click("hide");
    assert!(!app.sees("child"));
    assert_eq!(app.values_kept_for_tasks(), 0, "nothing leaks");
}

static HIT: Atom<usize> = atom(|| 0);

#[widget]
fn target(n: usize, #[prop] on_hit: Callback) -> impl View {
    button(("hit ", n)).on_press(on_hit)
}

#[widget]
fn equal_keys_page() -> impl View {
    column(each(
        [1, 2],
        |_| "same",
        |n| target(n).on_hit(move || HIT.set(n)),
    ))
}

// Bug: items with the same key shared their state, and the first ran the callback of the second.
#[test]
fn items_with_the_same_key_stay_apart() {
    let mut app = testing::open(equal_keys_page);
    for n in [1, 2] {
        app.click(&f!("hit {n}"));
        assert_eq!(HIT.get(), n);
    }
}

static AGREED: Atom<bool> = atom(|| false);

#[widget]
fn nested_inputs() -> impl View {
    let on = use_state(false);
    let state = on.with(|_| column(checkbox("state", on)));
    let atom = AGREED.with(|_| column(checkbox("atom", &AGREED)));
    column((state, atom, text((on, " ", &AGREED))))
}

// Bug: an input that was made while its own value was being read stopped the app.
#[test]
fn an_input_can_be_made_while_its_value_is_read() {
    let mut app = testing::open(nested_inputs);
    app.click("state");
    app.click("atom");
    assert!(app.sees("true true"));
}

fn render() -> &'static str {
    "the app's own render"
}

#[widget]
#[expect(unused_variables, reason = "the attribute has to reach the body")]
fn unusual(#[prop(default = "Close")] label: String) -> impl View {
    let unused = 0;
    column((
        render(),
        label,
        when(true, || each(["one", "two"], |s| *s, text)),
    ))
}

// Bug: each line of this widget did not compile, or gave a warning.
#[test]
fn a_widget_can_use_the_names_and_defaults_it_likes() {
    let mut app = testing::open(unusual);
    for text in ["the app's own render", "Close", "one", "two"] {
        assert!(app.sees(text), "{text}");
    }
}

#[hook]
fn use_boxed_toggle() -> (State<bool>, Box<dyn Fn()>) {
    let on = use_state(false);
    (on, Box::new(move || on.toggle()))
}

#[widget]
fn boxed_toggle() -> impl View {
    let (on, flip) = use_boxed_toggle();
    column((text(on), button("flip").on_press(flip)))
}

// Bug: a hook whose return type needs a conversion did not compile.
#[test]
fn a_hook_can_return_a_boxed_function() {
    let mut app = testing::open(boxed_toggle_page);
    app.click("flip");
    assert!(app.sees("true"));
}

fn boxed_toggle_page() -> impl View {
    boxed_toggle()
}

// Bug: both of these gave a warning, as the widget had met the expected lint elsewhere.
#[widget]
#[expect(dead_code, reason = "not used yet")]
fn planned() -> impl View {
    text("later")
}

#[widget]
#[expect(non_snake_case, reason = "named as in a design")]
fn Card() -> impl View {
    text("a card")
}

#[test]
fn a_widget_can_expect_a_lint_about_its_name_or_use() {
    assert!(testing::open(Card).sees("a card"));
}
