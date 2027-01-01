# Changelog

## Unreleased

Speed

- A long `list` takes less than half the instructions to draw while it scrolls: with 10,000 items, from 2.9 to 1.4 times those of plain GPUI's list.
- Building a widget makes fewer small allocations, and a control looks up the theme once.

New

- `select` reads a part of an atom, state or derived value: `USER.select(|user| user.name.clone())`. The widget is drawn again only when that part changes.
- `use_later(value)` gives a value a moment later than it changes, like `useDeferredValue` in React, so that slow work on what someone types does not hold up the typing.

Changed

- The key of an item in `each` and `list` needs `Hash`, where it needed `Debug`. Numbers and texts work as before. For your own key type, add `#[derive(Hash)]`. A float can no longer be a key.

## 0.1.0-alpha.4 (2026-12-28)

Speed

- A screen takes less time to draw. The row of texts and a button went from 2.68 to 1.07 times the instructions of plain GPUI, and the cards from 2.34 to 0.97. In time, about 1.25 and 1.1 times. Measured on Linux.

Styling

- New layout methods: `grid` with `column_span`, `column_span_full`, `column_start`, `row_span` and `row_start`; `container` for queries on the size of a box; `absolute`, `top`, `right`, `bottom`, `left`, `inset` and `z_index`; `grow_by`, `shrink`, `basis`, `align_self`, `aspect_ratio`, `overflow_hidden`, `overflow_x_hidden` and `overflow_y_hidden`. `Align::Baseline` and `Justify::Around` and `Evenly` are new.
- New box methods: a colour for each side of a border, `border_dashed`, a radius for each corner and each side, `radius_full`, `cursor(Cursor)`, several shadows, inset shadows and `Shadow::new(x, y, blur, color).spread(n)`, and `linear_gradient` for `background`.
- New text methods: `line_height`, `nowrap` and `truncate`. `image` has `object_fit(Fit)`.
- `Length` can be `percent(n)`, `rem(n)`, `FULL` or `AUTO`. A colour with alpha is `rgba(0xRRGGBBAA)`. A plain number has no alpha.
- States: `hover`, `active`, `group`, `group_hover`, `group_active` and `focus_visible` take any style method. `look()` makes a look that you keep and pass to `.look(..)`. `color_token(light, dark)` gives a colour that follows the theme.
- The CSS and Tailwind table on the docs site has a row for each.

Motion

- `.transition(150)` moves a value to its new place instead of switching at once. `motion(150).ease(Ease::Out).delay(50)` says how. `Ease` is `In`, `Out`, `InOut`, `Linear` or `Bezier(a, b, c, d)`.
- `.animate(keyframes(300).at(0, |it| ..).at(100, |it| ..))` runs keyframes, with `repeat`, `times`, `alternate`, `ease` and `delay`. `Keyframes::pulse()` and `Keyframes::fade_in()` are ready ones.
- `app(..).reduce_motion(true)` stops all motion, and the spinner stands still.
- New page: Motion on the docs site.

Changed behaviour

- A text that stays on one line keeps its width in a row.
- The effects of siblings may start in another order than before.
- An image with a border sits in a box, so the border is no longer drawn over the picture.
- A size in pixels holds in a tight row or column also when the other side is a part of the parent, as in `.width(240).height(FULL)`.
- A `text_field`, `text_area` or `select` with a width that is a part of the parent can be narrower than 200.
- A `scroll` moves its padding and gap in a look such as `hover`.
- A change draws the whole window again, and so does each frame of a running animation. An app with nothing that moves asks for no frame.

Breaking names

- The style methods moved from `Style` into `LayoutStyle`, `BoxStyle`, `WordStyle`, `StateStyle` and `MotionStyle`. `Style` keeps `look` and `style_if`, and `map_frame` is gone. All are in the prelude, so code that only calls the methods needs no change.
- `Shadow` is a struct. `Shadow::Small`, `Medium` and `Large` still work. `.shadow(..)` takes one shadow, an array or a `Vec`.
- `PressableStyle` is gone: use `Look`. `pressed` is gone: use `active`.
- `.background(..)` takes a colour or a gradient.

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
