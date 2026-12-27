//! A child of a widget keeps its own state, also in groups inside groups and in `each`.

use rustyui::{prelude::*, testing};

static ITEMS: Atom<Vec<u32>> = atom(|| vec![1, 2]);
static SHOWN: Atom<bool> = atom(|| false);

#[widget]
fn counter(name: String) -> impl View {
    let count = use_state(0);
    button((name, " count ", count)).on_press(move || count.update(|n| *n += 1))
}

fn counters(group: &'static str) -> Children {
    each(
        ITEMS.get(),
        |id| *id,
        move |id| counter(format!("{group} {id}")),
    )
}

#[widget]
fn groups() -> impl View {
    let inner = (counter("deep"), counters("deeper")).into_children();
    let middle = (counter("middle"), inner).into_children();
    column((
        when(SHOWN.get(), || counter("late")),
        counter("plain"),
        counters("near"),
        counters("far"),
        middle,
    ))
}

// Bug: a child takes the state of a position or of an item with the same key in another group.
#[test]
fn state_stays_with_its_child_in_nested_groups() {
    let mut app = testing::open_sized(groups, 800., 1200.);
    let clicked = ["plain", "near 2", "far 1", "middle", "deep", "deeper 2"];
    for name in clicked {
        app.click(&format!("{name} count 0"));
    }

    // Item 3 is new, the others move, and the second item with key 1 is told apart by its order.
    app.change(|| {
        ITEMS.set(vec![3, 2, 1, 1]);
        SHOWN.set(true);
    });
    for name in clicked {
        assert!(
            app.sees(&format!("{name} count 1")),
            "{name}: {:?}",
            app.tree()
        );
    }
    for name in [
        "late", "near 3", "near 1", "far 2", "far 3", "deeper 3", "deeper 1",
    ] {
        assert!(
            app.sees(&format!("{name} count 0")),
            "{name}: {:?}",
            app.tree()
        );
        assert!(
            !app.sees(&format!("{name} count 1")),
            "{name}: {:?}",
            app.tree()
        );
    }
}
