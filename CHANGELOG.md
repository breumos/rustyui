# Changelog

## 0.1.0-alpha.2 (2026-12-27)

- `f!` reads every escaped character in a char literal as one character, so `'\u{7d}'` works.
- A `const` atom or derived value now fails to compile. Declare them with `static`.
- A select reads the active option when a key arrives, so keys that arrive together act on the right one.
- A `link` opens only `http`, `https` and `mailto` addresses. A `mailto` address that attaches a file is refused.
- `HTTP://` image addresses get the same message as other web addresses.
- A long `checkbox`, `switch` or `radio_group` label wraps inside its parent, with the box level with the first line, instead of running over what is next to it.
- New planner example.

## 0.1.0-alpha.1

- The first alpha: state, atoms, the alpha widget set, `f!` text and the testing helpers.
