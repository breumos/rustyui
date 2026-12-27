# Changelog

## 0.1.0-alpha.3 (2026-12-27)

- New `pressable(name, child)` makes any content one button, such as a clickable card. `hover` and `pressed` change only colours, shadow and opacity. Screen readers say the name.
- Layouts, text, lists and images have new styling methods: `padding_x`, `padding_y`, padding on each side, `min_width`, `max_width`, `min_height`, `max_height`, `border` and one for each side, `shadow`, `opacity`, `weight`, `italic`, `underline`, `strikethrough`, `text_align`, `font` and `style_if`.
- `column` and `row` have `align`, `justify` and `wrap`. Text and headings have `max_lines`.
- Buttons have `small`, `large`, `width` and `grow`. `text_field`, `text_area` and `select` have `width` and `grow`. `checkbox` and `switch` have `hide_label`.
- On a control, `grow` takes the free room of a row, or the width of a column. The height stays.
- Controls get taller with a theme `text_size` above 14.
- `Theme` has new fields: `surface_hover`, `success`, `on_success`, `warning`, `on_warning`, `font` and `text_size`. A `Theme` written with every field must add them. One that ends in `..Theme::light()` needs no change.
- Faster: about 30% less time when one of 1,000 items changes (76.5 ms to 53.4 ms in our benchmark).
- A `const` atom or derived value shown in text now stops with a message that says to use `static` (issue 7).
- `select` and `radio_group` no longer pick an option that was removed before the next drawing (issue 8).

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
