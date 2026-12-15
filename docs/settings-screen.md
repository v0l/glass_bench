# Settings screen

`widgets::settings::SettingsScreen` draws a `core::settings::SettingsModel`. Every change below is additive: existing constructors, fields read by apps, events and examples keep working.

## Gaps and where each lives

| Gap | API | Drawn in |
|---|---|---|
| Sections | `Section::new(title, rows)`, `Category::sections(id, label, sections)` makes `RowKind::Heading` rows | `SettingsScreen::row`, headings are not focusable and the list skips them |
| Info row | `Row::info(id, label, value)`, `RowKind::Info`, not focusable, no event | `SettingsScreen::row` |
| Picker | `Row::picker(id, label, options, selected)`, `Outcome::Opened(path)`, `SettingsScreen::picker` holds the open path | an option page built by `SettingsScreen::build`, choosing sets `selected`, emits `Changed` and pops back |
| Live value on links | `Row::value(text)`, `SettingsModel::set(path, Value::Text)` replaces it | dim label then a drawn chevron (`Tree::chevron`, a shape, not a font glyph) |
| Detail line | `Row::detail(text)` | second dim line under the label, the page pitch grows to `TWO_LINE_PITCH_DP` |
| Category icon and summary | `Category::icon(key)`, `Category::summary(text)` | a tile with the key's first letter (`Tree::tile`), summary under the label, one line, ellipsis |
| Custom slot | `Row::custom(id, label)` and `SettingsScreen::build_with(t, window, &mut |t, row, id| ...)` | the app paints inside a row of the virtual list and owns its own focus cells |
| Push a value | `SettingsModel::set(path, value)` already existed and now also takes `Text` for Info, link and action rows, and a category path for its summary | no rebuild of the model, the next frame reads it |

Other rows, already supported: toggles, segmented controls for choices (always on wide layouts, and on narrow ones when up to five options fit in ten characters), sliders for Number rows with a step and a unit label (`Row::unit`), actions with a verb in the value slot (`Row::value`).

## Behaviour

- Up and Down skip rows that hold no focusable cell, so headings and Info rows are never focused.
- A tap on a Picker row opens it with no hover first. Back goes through `SettingsScreen::back`, which closes a picker before leaving the page.
- Search ignores headings.
- `SettingsScreen::pitch` and `list_id` must be passed to `Query::window` and `Tree::vlist` by the app (the screen does it inside `build`).

## Cost

Zero heap allocations per steady frame with sections, Info rows, Pickers and the custom slot present (`crates/widgets/tests/alloc.rs`). Callgrind on the noop backend, 1280x720, difference of a 2 and a 12 frame run:

| page | before | after |
|---|---|---|
| 45 rows | 762,333 | 788,059 |
| 2000 rows | 760,732 | 807,464 |

Only the visible window is built, so 2000 rows costs the same as 45.
