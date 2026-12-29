//! The made-up data of the apps. `react/src/data.js` has the same formulas.

pub const TODOS: u32 = 40;
pub const PROJECTS: u32 = 40;
pub const COLUMNS: usize = 6;
pub const CARDS: u32 = 480;
pub const STOCKS: u32 = 10_000;
pub const WATCHED: u32 = 60;
pub const TILES: u32 = 12;
pub const TRADES: u64 = 100;
pub const FIRST_TICK: u64 = 1000;
pub const CHANNELS: u32 = 40;
pub const MESSAGES: u32 = 200;
pub const SECTIONS: u32 = 4;
/// In each section.
pub const PANELS: u32 = 4;
/// In each panel.
pub const GROUPS: u32 = 5;
/// In each group.
pub const METRICS: u32 = 6;

pub const COLUMN_NAMES: [&str; COLUMNS] =
    ["Backlog", "Ready", "In progress", "Review", "Testing", "Done"];
const VERBS: [&str; 5] = ["Fix", "Design", "Write", "Review", "Ship"];
const NOUNS: [&str; 7] = [
    "login page", "invoice export", "search index", "mobile menu", "audit log", "billing flow", "sync engine",
];
const TAGS: [&str; 6] = ["bug", "new", "api", "ux", "docs", "ops"];
const WORDS: [&str; 16] = [
    "the", "release", "is", "ready", "after", "one", "more", "review", "of", "our", "new", "layout", "code", "and",
    "some", "tests",
];
const PEOPLE: [&str; 5] = ["Ada", "Max", "Lin", "Ian", "Eve"];

pub fn title(id: u32) -> String {
    let (verb, noun) = (VERBS[id as usize % 5], NOUNS[id as usize % 7]);
    format!("{verb} the {noun} {id}")
}

pub fn description(id: u32) -> String {
    format!("Reported by {} customers. See the notes of sprint {} first.", id % 90 + 3, id % 30)
}

pub fn due(id: u32) -> String {
    format!("Due in {} days", id % 14 + 1)
}

pub fn tag(id: u32, n: u32) -> &'static str {
    TAGS[(id + n * 2) as usize % 6]
}

pub fn person(id: u32) -> &'static str {
    PEOPLE[id as usize % 5]
}

pub fn points(id: u32) -> String {
    format!("{} pts", id % 8 + 1)
}

/// Whether the filter of the board keeps this card.
pub fn matches(id: u32) -> bool {
    id % 4 == 0
}

fn cents(id: u32, tick: u64) -> u64 {
    let id = u64::from(id);
    (id * 7919 + tick * (id % 13 + 1) * 37) % 100_000 + 100
}

pub fn price(id: u32, tick: u64) -> f64 {
    cents(id, tick) as f64 / 100.
}

pub fn change(id: u32, tick: u64) -> f64 {
    ((u64::from(id) * 31 + tick * 17) % 1000) as f64 / 100. - 5.
}

pub fn volume(id: u32) -> u64 {
    u64::from(id) * 6151 % 99_991
}

/// The eight number columns after the symbol and the change.
pub fn cells(id: u32, tick: u64) -> [String; 8] {
    let price = price(id, tick);
    [
        format!("{price:.2}"),
        format!("{:.2}", price - 0.02),
        format!("{:.2}", price + 0.02),
        format!("{}", volume(id)),
        format!("{:.2}", price * 1.03),
        format!("{:.2}", price * 0.97),
        format!("{:.2}", price * 0.99),
        format!("{:.1} B", price * 1.7),
    ]
}

pub fn symbol(id: u32) -> String {
    format!("S{id:05}")
}

pub fn trade(n: u64) -> String {
    let id = (n * 37 % u64::from(STOCKS)) as u32;
    let side = if n.is_multiple_of(2) { "BUY" } else { "SELL" };
    format!("#{n} {side} {} {} @ {:.2}", symbol(id), n % 90 * 10 + 10, price(id, n))
}

/// Sorts by price or by volume, the highest first.
pub fn sort(ids: &mut [u32], by_price: bool, tick: u64) {
    if by_price {
        ids.sort_by_key(|id| std::cmp::Reverse((cents(*id, tick), *id)));
    } else {
        ids.sort_by_key(|id| std::cmp::Reverse((volume(*id), *id)));
    }
}

/// How many words a message has at first.
pub fn words(id: u32) -> u32 {
    12 + id * 13 % 60
}

pub fn body(id: u32, words: u32) -> String {
    let word = |n| WORDS[(id * 3 + n * 7 + n / 16) as usize % 16];
    (0..words).map(word).collect::<Vec<_>>().join(" ")
}

pub fn metric(id: u32, changes: u32) -> String {
    format!("{} ms", (id * 37 + changes * 11) % 900 + 10)
}

/// The width of the projects after a number of steps of the divider.
pub fn sidebar(steps: i32) -> i32 {
    200 + steps % 60 * 2
}
