/** The counter of README.md. */
export const counter = `use rustyui::prelude::*;

#[widget]
fn counter(start: i32) -> impl View {
    let count = use_state(start);

    column((
        text(f!("Count: {count}")),
        button("Add").on_press(move || count.update(|n| *n += 1)),
        button("Reset").on_press(move || count.set(start)),
    ))
    .gap(8)
}

fn main() {
    app("Counter").run(|| counter(0));
}`;

export const reactLike = `// const [count, setCount] = useState(0)
let count = use_state(0);
// setCount(n => n + 1)
count.update(|n| *n += 1);
// \`Count: \${count}\`
text(f!("Count: {count}"))`;

/** The atoms of docs/api.md. */
export const atoms = `static CART: Atom<Vec<Item>> = atom(|| vec![]);
static TOTAL: Derived<u32> = derived(|| {
    CART.with(|items| items.iter().map(|i| i.price).sum())
});

CART.update(|items| items.push(item)); // in any event
text(f!("Total: {TOTAL}"))             // in any widget`;
