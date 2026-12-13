# Theming

A `Theme` holds every colour, size and motion number the components read. Two themes ship: `Theme::cinema()` and `Theme::daylight()`. This page lists the radius, padding and gap numbers each component uses today and where each lives.

## Radius, padding and gap per component

Values are dp in `Theme::cinema()`. A "pill" radius is half the height of the shape it rounds. Rows marked "code" are numbers written in the component, not read from the theme.

| component | number | cinema value | daylight | where |
|---|---|---|---|---|
| glass panel (dialog, bench panels) | radius | 44 | 24 | `theme.radii.panel`, ui/src/dialog.rs:47 |
| glass panel | ring width | 1.5 | 1.5 | `theme.glass.ring_width`, ui/src/look.rs:78 |
| panel frame | padding | 5 percent of width, clamped 16 to 36 | same | code, ui/src/dialog.rs:27 |
| panel frame | margin to the area edge | 24 | same | code, ui/src/dialog.rs:19 |
| panel frame | minimum size | 120 by 80 | same | code, ui/src/dialog.rs:19 |
| dialog | button gap | 16 | same | code, ui/src/dialog.rs:76 |
| dialog | width | 640 | same | code, ui/src/dialog.rs:83 |
| dialog | stack threshold room | 72 | same | code, ui/src/dialog.rs:84 |
| dialog | extra height | 120 | same | code, ui/src/dialog.rs:92 |
| dialog | body offset, stacked buttons offset | 8, 20 | same | code, ui/src/dialog.rs:94 and 97 |
| dialog button | radius | pill | pill | code, ui/src/dialog.rs:140 |
| card | radius | 20 | 12 | `theme.radii.card`, ui/src/card.rs:44 |
| card | edge ring width | 3 | 3 | `theme.card.edge_ring_width` |
| card | chip padding, chip inset | 14, 14 | same | `theme.card.chip_pad`, `chip_inset` |
| card | pill inset, pill gap | 14, 8 | same | `theme.card.pill_inset`, `pill_gap` |
| card | title gap | 20 | same | `theme.card.title_gap` |
| skeleton | radius | 20 | 12 | `theme.radii.skeleton`, ui/src/components.rs:467 |
| list row | radius | 8 | 8 | `theme.list.row_radius`, ui/src/list.rs:470 |
| list row | cell padding | 14 | 14 | `theme.list.cell_pad`, ui/src/list.rs:466 |
| list row | cell gap | 10 | 10 | `theme.list.cell_gap` |
| list tile cell | radius | 22 percent of the height | same | code, ui/src/list.rs:517 |
| list scroll bar | inset | 4 | 4 | `theme.list.bar_inset` |
| text input | radius | 24 | 12 | `theme.text_input.radius`, ui/src/input.rs:286 |
| text input | padding | 16 | 16 | `theme.text_input.pad`, ui/src/input.rs:39 |
| text input | minimum height | 48 | 48 | `theme.text_input.min_height` |
| segmented | cell radius | pill (28) | pill | code, ui/src/segmented.rs:495 |
| segmented | track radius | pill plus track padding (32) | same | code, ui/src/segmented.rs:485 |
| segmented | cell padding | 24 | 24 | `theme.segmented.pad` |
| segmented | gap, row gap | 4, 8 | same | `theme.segmented.gap`, `row_gap` |
| segmented | track padding | 4 | 4 | `theme.segmented.track_pad` |
| segmented | icon gap, count gap | 10, 10 | same | `theme.segmented.icon_gap`, `count_gap` |
| slider | track radius | pill (4) | pill (3) | code, ui/src/slider.rs:508 |
| slider | label gap | 12 | 12 | `theme.slider.gap`, ui/src/slider.rs:218 |
| slider | minimum height | 44 | 44 | `theme.slider.min_height` |
| stepper | gap, button inset | 8, 4 | same | `theme.slider.stepper_gap`, `button_inset` |
| toast | radius | pill | pill | code, ui/src/toast.rs:474 |
| toast | padding | 32 | 28 | `theme.spacing.tab_pad`, ui/src/toast.rs:400 |
| toast | gap between toasts | 10 | 10 | `ToastConfig::gap`, ui/src/toast.rs:24 |
| settings | row height | 56 | 56 | code, ui/src/settings_list.rs:27 |
| settings | row gap | 6 | 6 | code, ui/src/settings_list.rs:28 |
| settings | column share | 28 percent, clamped 200 to 360 | same | code, ui/src/settings_list.rs:31 |
| settings | gap between columns | 24 | 24 | code, ui/src/settings_list.rs:35 |
| settings | search field gap | 12 | 12 | code, ui/src/settings_list.rs:367 |
| settings row | radius, padding | 8, 14 | same | `theme.list.row_radius`, `cell_pad` |
| chart | bar radius | 8 | 4 | `theme.chart.bar_radius`, ui/src/chart.rs:456 |
| chart | gap | 10 | 10 | `theme.chart.gap` |
| tab bar | padding, gap | 32, 12 | 28, 12 | `theme.spacing.tab_pad`, `tab_gap` |
| tab pill | radius | pill | pill | code, ui/src/components.rs:157 |
| button | padding | 48 | 48 | `theme.spacing.button_pad` |
| back pill | radius | pill | pill | code, ui/src/back_pill.rs:49 |
| key hint bar | radius | pill | pill | code, ui/src/key_hints.rs:89 |
| key hint bar | cap padding, cap gap, cell gap, bar padding | 28, 12, 36, 24 | same | code, ui/src/key_hints.rs:30 |
| key cap | radius | 12 | 12 | code, ui/src/key_hints.rs:91 |
| on screen keyboard key | radius | 28 percent of the key height | same | code, ui/src/keyboard.rs:104 |
| widgets layout | small radius | 3 | 3 | `theme.spacing.small_radius` |
