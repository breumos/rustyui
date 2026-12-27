//! Corners of `f!` and `#[widget]` that once gave a wrong result or a confusing error.

use rustyui::prelude::*;

#[test]
fn braces_inside_a_character_literal_are_not_template_braces() {
    // Raw strings, so the template holds a backslash and not the character itself.
    assert_eq!(f!(r"{'\u{7d}'}"), "}");
    assert_eq!(f!(r"{'\u{7b}'}"), "{");
    assert_eq!(f!(r"{'\x7d'}{'\''}{'\\'}{'\n'}"), "}'\\\n");
    assert_eq!(f!(r"{'\u{7d}'} and {'\u{1F600}'}"), "} and \u{1F600}");
}
