//! An atom that is not a `static` is several values, so showing one stops with a message.

#![expect(
    clippy::declare_interior_mutable_const,
    reason = "the mistake under test"
)]

use rustyui::prelude::*;

#[test]
#[should_panic(expected = "declare it with `static`")]
fn showing_a_const_atom_stops_with_a_message() {
    const COUNT: Atom<i32> = atom(|| 0);
    let _ = f!("{COUNT}");
}

#[test]
#[should_panic(expected = "declare it with `static`")]
fn showing_a_const_derived_value_stops_with_a_message() {
    const ANSWER: Derived<i32> = derived(|| 42);
    let _ = f!("{ANSWER}");
}
