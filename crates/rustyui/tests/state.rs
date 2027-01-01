//! Atoms, derived values, effects and async work.

use rustyui::{prelude::*, testing};
use std::{cell::RefCell, time::Duration};

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn log(entry: impl Into<String>) {
    LOG.with_borrow_mut(|log| log.push(entry.into()));
}

/// What was logged since the last call.
fn logged() -> Vec<String> {
    LOG.take()
}

static PRICE: Atom<u32> = atom(|| 10);
static QUANTITY: Atom<u32> = atom(|| 1);
static TOTAL: Derived<u32> = derived(|| {
    log("calculate");
    PRICE.get() * QUANTITY.get()
});
static IS_BIG: Derived<bool> = derived(|| TOTAL.get() >= 100);

fn order(price: u32, quantity: u32) {
    PRICE.set(price);
    QUANTITY.set(quantity);
}

#[widget]
fn total() -> impl View {
    log("draw total");
    text(f!("total {TOTAL}"))
}

#[widget]
fn is_big() -> impl View {
    text(f!("big {IS_BIG}"))
}

#[widget]
fn shop() -> impl View {
    let raise = || order(20, 5);
    column((total(), is_big(), button("raise").on_press(raise)))
}

#[test]
fn an_event_calculates_once_and_draws_only_what_changed() {
    let mut app = testing::open(shop);
    logged();

    app.click("raise");
    assert!(app.sees("total 100") && app.sees("big true"));
    let calculations = logged().iter().filter(|e| *e == "calculate").count();
    assert_eq!(calculations, 1, "two writes, one calculation");

    app.change(|| order(25, 4));
    assert_eq!(logged(), ["calculate"], "the same total draws nothing");

    app.change(|| order(30, 4));
    assert!(app.sees("total 120"));
}

static AGE: Atom<u32> = atom(|| 20);
static IS_ADULT: Derived<bool> = derived(|| AGE.get() >= 18);
static ENTRY: Derived<&str> = derived(|| if IS_ADULT.get() { "come in" } else { "sorry" });

#[widget]
fn door() -> impl View {
    text(ENTRY.get())
}

#[test]
fn a_derived_value_keeps_following_after_an_equal_result() {
    let mut app = testing::open(door);
    app.change(|| AGE.set(30));
    assert!(app.sees("come in"));
    app.change(|| AGE.set(10));
    assert!(app.sees("sorry"));
}

async fn fetch_user(id: u32) -> Result<String, String> {
    sleep(Duration::from_millis(50)).await;
    if id == 3 {
        return Err("not found".to_string());
    }
    Ok(f!("user {id}"))
}

#[widget]
fn profile(id: u32) -> impl View {
    use_effect(id, |id| {
        log(f!("open {id}"));
        on_cleanup(move || log(f!("close {id}")));
    });
    let double = use_memo(id, |id| {
        log("memo");
        id * 2
    });
    match use_resource(id, fetch_user) {
        Resource::Loading => text("loading").view(),
        Resource::Ready(name) => row((text(name), text(("x", double)))).view(),
        Resource::Failed(message) => text(message).color(0xcc0000).view(),
    }
}

#[widget]
fn profile_page() -> impl View {
    let id = use_state(1);
    let show = use_state(true);
    let other = use_state(0);
    column((
        button("next").on_press(move || id.update(|id| *id += 1)),
        button("hide").on_press(move || show.set(false)),
        button("other").on_press(move || other.update(|n| *n += 1)),
        text(f!("other {other}")),
        when(show.get(), move || profile(id.get())),
    ))
}

#[test]
fn memo_effect_and_resource_follow_their_input() {
    const LOADED: Duration = Duration::from_millis(60);
    logged();
    let mut app = testing::open(profile_page);
    assert!(app.sees("loading"));
    app.advance(LOADED);
    assert!(app.sees("user 1") && app.sees("x2"));
    assert_eq!(logged(), ["memo", "open 1"]);

    app.click("other");
    assert_eq!(logged(), [""; 0], "the input is the same");

    app.click("next");
    assert!(app.sees("loading"), "the old user must not stay");
    app.advance(LOADED);
    assert!(app.sees("user 2"));
    assert_eq!(logged(), ["memo", "close 1", "open 2"]);

    app.click("next");
    app.advance(LOADED);
    assert!(app.sees("not found"));
    logged();

    app.click("hide");
    assert_eq!(logged(), ["close 3"]);
}

#[widget]
fn saver() -> impl View {
    let saves = use_state(1);
    let save = move || {
        spawn(async move {
            sleep(Duration::from_millis(50)).await;
            saves.update(|n| *n += 1);
            log(f!("the task saw {saves}"));
        });
    };
    button("save").on_press(save)
}

#[widget]
fn saver_page() -> impl View {
    let show = use_state(true);
    column((
        when(show.get(), saver),
        button("leave").on_press(move || show.set(false)),
    ))
}

#[test]
fn a_task_can_use_state_after_its_widget_is_gone() {
    logged();
    let mut app = testing::open(saver_page);
    app.click("save");
    app.click("leave");
    assert!(!app.sees("save"));
    app.advance(Duration::from_millis(60));
    assert_eq!(logged(), ["the task saw 2"]);
    assert_eq!(app.values_kept_for_tasks(), 0, "nothing leaks");
}

#[test]
#[should_panic(expected = "add #[widget] above it")]
fn a_hook_outside_a_widget_says_to_add_widget() {
    let _ = use_state(0);
}

static LOADED: Atom<i32> = atom(|| 0);

#[widget]
fn loaded_page() -> impl View {
    text(&LOADED)
}

// Bug: an app that loads its data in `main` opened without it.
#[test]
fn an_atom_set_before_the_app_starts_is_kept() {
    LOADED.set(5);
    let mut app = testing::open(loaded_page);
    assert!(app.sees("5"));
}

static CART: Atom<Vec<u32>> = atom(|| vec![1]);
static VIEWS: Atom<u32> = atom(|| 0);

#[widget]
fn cart_size() -> impl View {
    let size = use_memo((), |()| {
        log("count");
        CART.with(Vec::len)
    });
    text(f!("{size} items, {VIEWS} views"))
}

// Bug: an atom that `use_memo` read was not followed, so the result went stale.
#[test]
fn a_memo_follows_the_atoms_it_reads() {
    logged();
    let mut app = testing::open(cart_size);
    app.change(|| VIEWS.set(1));
    assert!(app.sees("1 items, 1 views"));
    assert_eq!(logged(), ["count"], "nothing it reads changed");

    for size in 2..4 {
        app.change(|| CART.update(|cart| cart.push(0)));
        assert!(app.sees(&f!("{size} items, 1 views")));
    }
    assert_eq!(logged(), ["count"; 2]);
}

static ORDERS: Atom<Vec<u32>> = atom(|| vec![1]);

#[widget]
fn orders() -> impl View {
    let first = ORDERS.with(|orders| orders[0]);
    let size = use_memo((), |()| ORDERS.with(Vec::len) + ORDERS.with(Vec::len));
    let last = ORDERS.with(|orders| orders[orders.len() - 1]);
    text(f!("{first} to {last}, twice {size}"))
}

// A widget notes a value that it reads again only once, but each memo needs its own note of it.
#[test]
fn a_memo_follows_an_atom_that_its_widget_read_before() {
    let mut app = testing::open(orders);
    assert!(app.sees("1 to 1, twice 2"));
    for last in 2..4 {
        app.change(|| ORDERS.update(|orders| orders.push(last)));
        let twice = last * 2;
        assert!(app.sees(&f!("1 to {last}, twice {twice}")));
    }
}

#[derive(Clone)]
struct Person {
    name: &'static str,
    age: u32,
}

static PERSON: Atom<Person> = atom(|| Person {
    name: "Ada",
    age: 36,
});

#[widget]
fn greeting() -> impl View {
    let name = PERSON.select(|person| person.name);
    log(name);
    text(f!("Hello {name}"))
}

#[test]
fn a_widget_that_selects_a_part_follows_only_that_part() {
    let mut app = testing::open(greeting);
    logged();
    for age in 37..40 {
        app.change(|| PERSON.update(|person| person.age = age));
    }
    assert!(logged().is_empty(), "only the age changed");
    for name in ["Bo", "Cy"] {
        app.change(|| PERSON.update(|person| person.name = name));
        assert!(app.sees(&f!("Hello {name}")));
    }
    assert_eq!(logged(), ["Bo", "Cy"]);
}

#[widget]
fn name_and_age() -> impl View {
    let name = PERSON.select(|person| person.name);
    let age = PERSON.with(|person| person.age);
    let again = PERSON.select(|person| person.name);
    text(f!("{name} is {age}, {again}"))
}

#[test]
fn a_part_does_not_hide_a_read_of_the_whole_value() {
    let mut app = testing::open(name_and_age);
    for age in 1..4 {
        app.change(|| PERSON.update(|person| person.age = age));
        assert!(app.sees(&f!("Ada is {age}, Ada")));
    }
}

static IS_OLD: Derived<bool> = derived(|| {
    log("is old");
    PERSON.select(|person| person.age) > 50
});

#[widget]
fn age_group() -> impl View {
    let old = IS_OLD.select(|old| if *old { "old" } else { "young" });
    let letters = use_memo((), |()| {
        log("letters");
        PERSON.select(|person| person.name).len()
    });
    text(f!("{old}, {letters} letters"))
}

#[test]
fn derived_values_and_memos_can_select() {
    let mut app = testing::open(age_group);
    assert!(app.sees("young, 3 letters"));
    logged();
    app.change(|| PERSON.update(|person| person.age = 60));
    assert!(app.sees("old, 3 letters"));
    assert_eq!(logged(), ["is old"]);
    for (name, seen) in [("Bo", "old, 2 letters"), ("Cleo", "old, 4 letters")] {
        app.change(|| PERSON.update(|person| person.name = name));
        assert!(app.sees(seen));
        assert_eq!(logged(), ["letters"]);
    }
}

static WORDS: Atom<Vec<&str>> = atom(|| vec!["one", "two"]);

#[widget]
fn word(index: usize) -> impl View {
    text(WORDS.select(move |words| words[index]))
}

#[widget]
fn words() -> impl View {
    column(each(0..WORDS.with(Vec::len), |index| *index, word))
}

// The row of a removed item is still there when the change arrives.
#[test]
fn a_row_is_not_asked_for_an_item_that_is_gone() {
    let mut app = testing::open(words);
    app.change(|| WORDS.update(|words| words.truncate(1)));
    assert!(app.sees("one") && !app.sees("two"));
}

#[widget]
fn own_part() -> impl View {
    let pair = use_state((1, 1));
    let first = pair.select(|pair| pair.0);
    column((
        text(f!("first {first}")),
        button("one").on_press(move || pair.update(|pair| pair.0 += 1)),
        button("other").on_press(move || pair.update(|pair| pair.1 += 1)),
    ))
}

#[test]
fn a_part_of_the_state_of_a_widget_can_be_selected() {
    let mut app = testing::open(own_part);
    for first in 2..4 {
        app.click("other");
        app.click("one");
        assert!(app.sees(&f!("first {first}")));
    }
}

#[widget]
fn finder() -> impl View {
    let query = use_state(String::new());
    let slow = use_later(query.get());
    let is_old = slow != query.get();
    let found = use_memo(slow, |query| {
        log(f!("search {query}"));
        f!("found {query}")
    });
    column((
        text_field("Search", query),
        text(f!("typed {query}")),
        text(found),
        when(is_old, || text("old")),
    ))
}

const MOMENT: Duration = Duration::from_millis(30);

fn finder_page() -> impl View {
    column(when(ONLINE.get(), finder))
}

fn open_finder() -> testing::TestApp {
    let mut app = testing::open(finder_page);
    assert!(app.sees("found "), "the first value is there at once");
    app.click("Search");
    logged();
    app
}

#[test]
fn a_later_value_lets_the_letters_show_first_and_searches_once() {
    let mut app = open_finder();
    for letter in ["m", "i", "l", "k"] {
        app.type_text(letter);
        app.advance(MOMENT);
    }
    assert!(app.sees("typed milk") && app.sees("found ") && app.sees("old"));
    assert!(logged().is_empty());
    app.advance(MOMENT);
    assert!(app.sees("found milk") && !app.sees("old"));
    assert_eq!(logged(), ["search milk"]);
}

#[test]
fn a_later_value_does_not_wait_for_an_end_of_the_typing() {
    let mut app = open_finder();
    for _ in 0..20 {
        app.type_text("a");
        app.advance(MOMENT);
    }
    // 600 milliseconds, with a search at the latest 250 after the first letter that waits.
    assert_eq!(logged().len(), 2);
}

#[test]
fn a_later_value_that_changes_back_or_is_removed_does_nothing() {
    let mut app = open_finder();
    app.type_text("a");
    app.press("backspace");
    app.advance(MOMENT * 10);
    assert!(app.sees("typed ") && !app.sees("old"));
    app.type_text("b");
    app.change(|| ONLINE.set(false));
    app.advance(MOMENT * 10);
    assert!(logged().is_empty());
    assert_eq!(app.values_kept_for_tasks(), 0);
}

static ONLINE: Atom<bool> = atom(|| true);

#[widget]
fn chat() -> impl View {
    if ONLINE.get() {
        use_effect((), |()| {
            log("connect");
            on_cleanup(|| log("disconnect"));
        });
    }
    text(f!("online {ONLINE}"))
}

// Bug: an effect in an `if` went on after the `if` turned false, and did not start again.
#[test]
fn an_effect_in_an_if_stops_and_starts_with_it() {
    logged();
    let mut app = testing::open(chat);
    app.change(|| ONLINE.set(false));
    app.change(|| ONLINE.set(true));
    assert_eq!(logged(), ["connect", "disconnect", "connect"]);
}

static SECONDS: Atom<u32> = atom(|| 0);

fn tick() {
    spawn(async {
        sleep(Duration::from_secs(1)).await;
        SECONDS.update(|n| *n += 1);
        tick();
    });
}

// Bug: state was kept until a moment without any task, which never comes with a clock.
#[test]
fn a_clock_does_not_keep_the_state_of_removed_widgets() {
    let mut app = testing::open(saver_page);
    app.change(tick);
    app.click("leave");
    assert_eq!(app.values_kept_for_tasks(), 1);
    app.advance(Duration::from_secs(1));
    assert_eq!(app.values_kept_for_tasks(), 0);
}

static LOOP: Atom<bool> = atom(|| false);
static LEFT: Derived<u32> = derived(|| if LOOP.get() { RIGHT.get() } else { 1 });
static RIGHT: Derived<u32> = derived(|| LEFT.get() + 1);

// Bug: a cycle that was not there at first gave an old value, without a message.
#[test]
#[should_panic(expected = "a derived value cannot be calculated from itself")]
fn a_cycle_that_appears_later_stops() {
    let mut app = testing::open(|| text(&RIGHT));
    app.change(|| LOOP.set(true));
}

fn count_up(n: State<u32>) {
    spawn(async move {
        sleep(Duration::from_secs(1)).await;
        n.update(|n| *n += 1);
        log(f!("clock {n}"));
        count_up(n);
    });
}

#[widget]
fn clock() -> impl View {
    let seconds = use_state(0);
    let saving = use_state(true);
    use_effect(seconds, count_up);
    let save = move || {
        spawn(async move {
            sleep(Duration::from_secs(1)).await;
            spawn(async move {
                sleep(Duration::from_secs(1)).await;
                saving.set(false);
                log(f!("saving {saving}"));
            });
        });
    };
    button("save").on_press(save)
}

#[widget]
fn clock_page() -> impl View {
    let show = use_state(true);
    column((
        when(show.get(), clock),
        button("leave").on_press(move || show.set(false)),
    ))
}

// Bug: a task that was started by a task stopped the app once its widget was gone.
#[test]
fn a_task_started_by_a_task_can_use_state_after_its_widget_is_gone() {
    logged();
    let mut app = testing::open(clock_page);
    app.click("save");
    app.click("leave");
    app.advance(Duration::from_secs(1));
    app.advance(Duration::from_secs(1));
    assert_eq!(logged(), ["clock 1", "clock 2", "saving false"]);
}
