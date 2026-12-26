//! The to-do app from `docs/api.md`, letter for letter. Run it with `cargo run --example todo`,
//! and test it with `cargo test --example todo`.
#![cfg_attr(rustfmt, rustfmt_skip)]
#![allow(clippy::redundant_closure, reason = "the documentation shows how a first value is made")]

use rustyui::prelude::*;

#[derive(Clone, PartialEq)]
struct Todo { id: u32, title: String, done: bool }

static TODOS: Atom<Vec<Todo>> = atom(|| vec![]);
static LEFT: Derived<usize> = derived(|| TODOS.with(|list| list.iter().filter(|t| !t.done).count()));

#[widget]
fn todo_app() -> impl View {
    column((
        heading1("Todos"),
        add_todo(),
        each(TODOS.get(), |t| t.id, |t| {
            let id = t.id;
            todo_row(t)
                .on_toggle(move || TODOS.update(|list| {
                    if let Some(t) = list.iter_mut().find(|t| t.id == id) { t.done = !t.done }
                }))
                .on_remove(move || TODOS.update(|list| list.retain(|t| t.id != id)))
        }),
        text(f!("{LEFT} left")),
    ))
    .gap(12)
    .padding(16)
}

#[widget]
fn add_todo() -> impl View {
    let title = use_state(String::new());
    let next_id = use_state(1);

    let add = move || {
        if title.get().is_empty() { return }
        let todo = Todo { id: next_id.get(), title: title.get(), done: false };
        TODOS.update(|list| list.push(todo));
        next_id.update(|n| *n += 1);
        title.set(String::new());
    };

    row((
        text_field("New todo", title).on_submit(add),
        button("Add").on_press(add),
    ))
    .gap(8)
}

#[widget]
fn todo_row(todo: Todo, #[prop] on_toggle: Callback, #[prop] on_remove: Callback) -> impl View {
    let mark = if todo.done { "[x]" } else { "[ ]" };
    row((
        button(f!("{mark} {todo.title}")).on_press(on_toggle),
        icon_button("x", f!("Delete {todo.title}")).on_press(on_remove),
    ))
    .gap(8)
}

fn main() {
    app("Todos").run(todo_app);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustyui::testing;

    #[test]
    fn todos_are_added_done_and_deleted() {
        let mut app = testing::open(todo_app);
        assert!(app.sees("0 left"));

        app.click("New todo");
        app.type_text("Buy milk");
        app.click("Add");
        assert!(app.sees("[ ] Buy milk"));
        assert!(app.sees("1 left"));

        app.click("New todo");
        app.type_text("eggs");
        app.press("enter");
        assert!(app.sees("2 left"));

        app.click("[ ] Buy milk");
        assert!(app.sees("[x] Buy milk"));
        assert!(app.sees("1 left"));

        app.click("Delete Buy milk");
        assert!(!app.sees("[x] Buy milk"));
        assert!(app.sees("[ ] eggs"));
    }

    #[test]
    fn atoms_start_fresh_in_the_next_app() {
        let mut first = testing::open(todo_app);
        first.click("New todo");
        first.type_text("milk");
        first.press("enter");
        assert!(first.sees("1 left"));

        let mut second = testing::open(todo_app);
        assert!(second.sees("0 left"));
    }
}
