# Alpha rules

Rev: 2 | Updated: 2026-12-27

| id | Rule | From |
|---|---|---|
| BR-01 | Everything shown in `docs/api.md` compiles and behaves as described there, except items it marks as not designed or not in the alpha | U-02, U-05 |
| BR-02 | Must ship: column, row, stack, scroll, spacer, divider, text, heading1 to heading6, image, icon, button (primary, secondary, danger), icon_button, link, text_field, checkbox, switch, select, dialog, list | U-03, U-08 |
| BR-03 | Ship if they work: text_area, radio_group, tabs, tooltip, toast, spinner | U-03 |
| BR-04 | Not in the alpha: slider, date picker, table, menu, combobox, navigation, web, mobile. Grid layout and basic animation joined in alpha.4 | U-03, U-33 |
| BR-05 | Widgets are plain functions with full names. Layout uses no macros | U-04 |
| BR-06 | App code never needs a GPUI type, a context argument, an element id or a performance control | U-02 |
| BR-07 | There is no provider. State is `State<T>` or an atom | U-01 |
| BR-08 | Text accepts one value or a group of up to 12. `f!` is optional | U-06, U-07 |
| BR-09 | `#[widget]` is needed only for a widget with state or optional props. Forgetting it on a stateful function used twice stops with a message that says to add it | U-09 |
| BH-01 | Every control works with the keyboard alone: Tab reaches it, Enter or Space operates it, focus is visible | ASSUMED |
| BH-02 | Every control reports a role, a name and its state (checked, disabled, expanded, selected) to screen readers | U-02, api.md |
| BH-03 | A disabled control ignores mouse and keyboard and is skipped by Tab | ASSUMED |
| BH-04 | A dialog traps focus, closes on Escape, and gives focus back to what had it | ASSUMED |
| BH-05 | Setting `THEME` restyles every built-in widget at once. Text keeps a contrast of at least 4.5 to 1 in both themes | ASSUMED |
| NF-01 | `list` with 10,000 items builds only the rows near the visible area | api.md |
| NF-02 | Drawing a screen costs about 1.2 times what the same screen costs in plain GPUI, in processor instructions and in time | U-32 |
| BR-10 | Every CSS area that GPUI supports can be styled from RustyUI: the 14 that were partly there and the 12 that were not exposed. Names sound like Tailwind but are full words with the value as an argument, as `.padding(16)` | U-33 |
