# Theming

A `Theme` holds every colour, size and motion number the components read. Two themes ship: `Theme::cinema()` and `Theme::daylight()`.

## One frame style

`theme.frame` is a `FrameStyle`: radius, pad (an `Insets` per side), gap, border width and min height, all in dp. It is the default for every framed component. `theme.frames` holds one `FrameStyleOverride` per `Framed` part (panel, card, skeleton, list_row, text_input, segmented, slider_track, toast, settings, chart_bar, plan_tile). Each field is an `Option`, and a part with nothing set reads `theme.frame` as it is.

`Theme::resolve` writes the resolved frames into the component tokens the painters read (`radii.panel`, `list.row_radius`, `text_input.pad` and the rest), so drawing reads plain numbers and never looks at the frame tables per draw call. `with_frame` and `with_frame_override` resolve for you. A radius of `PILL` (in TOML, `"pill"`) means half the height of the shape.

```rust
let theme = Theme::cinema()
    .with_frame(FrameStyle { radius: 0.0, pad: Insets::all(6.0), gap: 2.0, border: 1.0, min_height: 44.0 })
    .with_frame_override(Framed::Card, FrameStyleOverride { radius: Some(12.0), ..FrameStyleOverride::NONE });
```

The cinema overrides carry the numbers each component used before the frame existed, so cinema and daylight draw exactly as before. `with_frame` clears every override, so one frame changes every framed component.

## From a file

With the `toml` feature, `Theme::from_toml(base, text)` reads a `[frame]` table and one `[part.frame]` table per part. A key in `[frame]` clears the same key in every part override of the base, then the part tables apply on top. `pad` takes one number, `[vertical, horizontal]` or `[top, right, bottom, left]`.

```toml
[frame]
radius = 28
pad = 40
gap = 24
border = 3
min_height = 72

[card.frame]
radius = 36

[toast.frame]
radius = "pill"
```

The two fixtures in `crates/ui/tests/themes/` (flat and rounded) are drawn by the gallery as `theme-flat-*` and `theme-rounded-*` stills at 1280x720 and 412x900.

## Colours and the palette

`[colors]` sets `paper`, `ink` and `accent`. `[palette]` names any colour an app needs (an error red, a live dot, a brand tint) so the app reads `theme.color("error")` instead of writing a literal. A value is `"#rrggbb"`, `"#rrggbbaa"`, `[r, g, b]`, `[r, g, b, a]`, a tone (`paper`, `ink`, `accent`, `black`, `white`), or `"mix A B t"`, each with an optional alpha after it (`"#3b4f8a 0.26"`, `"mix ink paper 0.5 0.25"`). Tones and mixes resolve at read time against the theme's own colours, so a palette entry written as `ink` follows a look that changes ink. Text in the accent colour, such as a link, takes `accent_text` in a part's colour (or `Skin::accent_text`), which reads on a panel where `accent` may not. The palette is a shared slice, so a `Theme` stays small and `Copy`; loading a file allocates it once.

## Looks from one file

`Look::load_toml(base, text)` reads the theme tables above and a `[look.<surface>.<state>]` table of effect stacks from the same file. `Look::restyle(name)` swaps a whole preset in (`PRESETS`: cinema, flat, neon) while keeping the app's palette, frames and quality: the preset's paper, ink, accent and surface stacks win, and flat also takes `FLAT_FRAME`. `Look::load_styled(base, text, name)` loads the file, restyles to `name`, then applies a `[style.<name>]` table (the same tables again, such as `[style.flat.palette]`) so an app can tune a palette entry per preset.

## The global default

`Theme::default()`, `Skin::default()` and `Look::default()` read a process wide default that starts as cinema. Set it once at app start up with `set_default_theme(theme)`, `set_default_look(look)` or `set_default_frame(frame)`; a look set this way is what `Look::default()` returns, and `palette_color(name)` reads the global palette without copying the theme. An explicit theme always wins: every constructor that takes a `Theme` ignores the global, and a `Skin` or `Look` copies the theme when it is built, so the global is never read or locked while drawing.

Tests pass explicit themes. A test that needs the global wraps its body in `with_default_theme(theme, || ...)` or `with_default_look(look, || ...)`, which holds a process wide lock for the call, restores the previous global afterwards (also on panic) and nests on one thread. That keeps it safe under `cargo test`, where tests share a process, and under nextest, where each test has its own.

## Radius, padding and gap per component

Values are dp in `Theme::cinema()`. A "pill" radius is half the height of the shape it rounds. Rows marked "code" are numbers written in the component, not read from the theme. Rows that start with a part name resolve through that `Framed` part.

| component | number | cinema value | daylight | where |
|---|---|---|---|---|
| glass panel (dialog, bench panels) | radius | 44 | 24 | panel radius, `theme.radii.panel` |
| glass panel | ring width | 1.5 | 1.5 | panel border, `theme.glass.ring_width` |
| header bar | height, pad, gap, title, fill alpha | tab height, tab pad, tab gap, title size, 0 | same | `theme.header_bar.height`, `pad`, `gap`, `title_size`, `title_alpha`, `fill_alpha` |
| icon tab bar | mark size, mark gap | 28, 6 | same | `theme.segmented.mark_size`, `mark_gap` |
| floating tab bar | inset, shadow blur, alpha, dy | 16, 24, 0.35, 8 | same | `theme.segmented.float_inset`, `float_shadow_blur`, `float_shadow_alpha`, `float_shadow_dy` |
| avatar | ring width, ring colour, gap | card edge ring width, accent, half pill gap | same | `theme.avatar.ring_width`, `ring_color`, `gap` |
| glass panel | gradient wash, stops, angle, alpha | none, white to black, 160, 0 | same | `theme.panel.wash_from`, `wash_to`, `wash_angle`, `wash_alpha` |
| card | gradient wash, stops, angle, alpha | none, white to black, 160, 0 | same | `theme.card.wash_from`, `wash_to`, `wash_angle`, `wash_alpha` |
| panel frame | padding | 5 percent of width, from 16 to 36 | same | panel pad, `theme.panel.pad_share`, `pad_min`, `pad_grow` |
| panel frame | margin to the area edge | 24 | same | `theme.panel.margin` |
| panel frame | minimum size | 120 by 80 | same | `theme.panel.min_w`, panel min height |
| dialog | button gap | 16 | same | panel gap, `theme.panel.gap` |
| drawer | width | 30 percent of width, from 280 to 420 | same | `theme.panel.drawer_share`, `drawer_min_w`, `drawer_max_w` |
| drawer | glide time | 0.32 s, none with reduced motion | same | `theme.panel.drawer_glide` |
| dialog | width | 640 | same | code, crates/ui/src/dialog.rs |
| dialog | stack threshold room | 72 | same | code, crates/ui/src/dialog.rs |
| dialog | extra height | 120 | same | code, crates/ui/src/dialog.rs |
| dialog | body offset, stacked buttons offset | 8, 20 | same | code, crates/ui/src/dialog.rs |
| dialog button | radius | pill | pill | code, crates/ui/src/dialog.rs |
| card | radius | 20 | 12 | card radius, `theme.radii.card` |
| card | edge ring width | 3 | 3 | card border, `theme.card.edge_ring_width` |
| card | chip inset, pill inset | 14, 14 | same | card pad, `theme.card.chip_inset`, `pill_inset` |
| card | pill gap | 8 | 8 | card gap, `theme.card.pill_gap` |
| card | chip padding | 14 | same | `theme.card.chip_pad` |
| card | title gap | 20 | same | `theme.card.title_gap` |
| skeleton | radius | 20 | 12 | skeleton radius, `theme.radii.skeleton` |
| list row | radius | 8 | 8 | list_row radius, `theme.list.row_radius` |
| list row | cell padding | 14 | 14 | list_row pad, `theme.list.cell_pad` |
| list row | cell gap | 10 | 10 | list_row gap, `theme.list.cell_gap` |
| list tile cell | radius | 22 percent of the height | same | code, crates/ui/src/list.rs |
| list scroll bar | inset | 4 | 4 | `theme.list.bar_inset` |
| scroll view | edge fade length, edge alpha | 28, 0.55 | same | `theme.scroll_view.fade`, `edge_alpha` |
| text input | radius | 24 | 12 | text_input radius, `theme.text_input.radius` |
| text input | padding | 16 | 16 | text_input pad, `theme.text_input.pad` |
| text input | minimum height | 48 | 48 | text_input min height |
| text input | caret colour | `Auto` | `Auto` | `theme.text_input.caret`, a `CaretColour`. `Auto` is the colour each path drew before: the theme ink on the free function field (light field), the theme paper on the widget layer field (dark field). `Ink`, `Paper` and `Explicit` mean the same colour on both paths. It never changes the text colour |
| segmented | cell radius | pill | pill | segmented radius, `theme.segmented.radius` |
| segmented | track radius | cell radius plus track padding | same | segmented radius |
| segmented | ring width | 1.5 | 1.5 | segmented border, `theme.segmented.border` |
| segmented | cell padding | 24 | 24 | segmented pad, `theme.segmented.pad` |
| segmented | gap | 4 | 4 | segmented gap, `theme.segmented.gap` |
| segmented | height | 56 | 56 | segmented min height, `theme.segmented.height` |
| segmented | row gap, track padding | 8, 4 | same | `theme.segmented.row_gap`, `track_pad` |
| segmented | icon gap, count gap | 10, 10 | same | `theme.segmented.icon_gap`, `count_gap` |
| slider | track radius | pill | pill | slider_track radius, `theme.slider.track_radius` |
| slider | label gap | 12 | 12 | slider_track gap, `theme.slider.gap` |
| slider | minimum height | 44 | 44 | slider_track min height |
| slider | label alpha, ink alpha | 0.9, 0.95 | same | `theme.slider.label_alpha`, `ink_alpha` |
| slider | focus epsilon, thumb shadow dy | 0.02, 2 | same | `theme.slider.focus_epsilon`, `thumb_shadow_dy` |
| stepper | gap, button inset | 8, 4 | same | `theme.slider.stepper_gap`, `button_inset` |
| toast | radius | pill | pill | toast radius, `theme.toast.radius` |
| toast | padding | 32 | 28 | toast pad, `theme.toast.pad` |
| toast | gap between toasts | 10 | 10 | `ToastConfig::gap` |
| settings | row height | 56 | 56 | settings min height, `theme.settings.row_h` |
| settings | row gap | 6 | 6 | settings gap, `theme.settings.gap` |
| settings | column share | 28 percent, from 200 to 360 | same | `theme.settings.column_share`, `column_min`, `column_max` |
| settings | gap between columns | 24 | 24 | `theme.settings.column_gap` |
| settings | search field gap | 12 | 12 | `theme.settings.search_gap` |
| settings row | radius, padding | 8, 14 | same | list_row |
| chart | bar radius | 8 | 4 | chart_bar radius, `theme.chart.bar_radius` |
| chart | gap | 10 | 10 | `theme.chart.gap` |
| chart | axis char width, readout alpha | 0.68, 0.95 | same | `theme.chart.char_w`, `readout_alpha` |
| chart | focus epsilon | 0.02 | same | `theme.chart.focus_epsilon` |
| transport | knob radius, focus knob radius | 12, 18 | same | `theme.transport.knob_r`, `knob_r_focus` |
| transport | track alpha, played alpha, mark alpha | 0.2, 0.95, 0.9 | same | `theme.transport.track_alpha`, `played_alpha`, `mark_alpha` |
| transport | bubble radius, shadow blur, fill alpha | 20, 30, 0.96 | same | `theme.transport.bubble_radius`, `bubble_shadow_blur`, `bubble_fill_alpha` |
| transport | caption plate padding, radius | 18, 16 | same | `theme.transport.plate_pad`, `plate_radius` |
| feed stack row | glass dark, ring ratio | 0.35, 0.2 | same | `theme.feed_stack.glass_dark`, `ring_ratio` |
| feed stack row | initial fade, text alpha, title slack | 0.6, 0.95, 4 | same | `theme.feed_stack.initial_fade`, `text_alpha`, `title_slack` |
| epg block | radius, padding | 14, 14 | same | `theme.epg.block_radius`, `block_pad` |
| epg block | rest alpha, focused ring alpha | 0.13, 0.55 | same | `theme.epg.rest`, `ring_focus` |
| epg block | title size, time size | 24, 19 | same | `theme.epg.title_size`, `time_size` |
| epg tick | label size, tick width | 22, 1.5 | same | `theme.epg.tick_label_size`, `tick_w` |
| epg now line | width, radius, head | 3, 1.5, 14x8 | same | `theme.epg.now_w`, `now_radius`, `now_head_w` |
| room tile | name alpha, line alpha | 0.8, 0.65 | same | `theme.room_tile.name_alpha`, `line_alpha` |
| room tile | focus epsilon | 0.02 | same | `theme.room_tile.focus_epsilon` |
| tab bar | padding, gap | 32, 12 | 28, 12 | `theme.spacing.tab_pad`, `tab_gap` |
| tab pill | radius | pill | pill | code, crates/ui/src/components.rs |
| button | padding | 48 | 48 | `theme.spacing.button_pad` |
| back pill | radius | pill | pill | code, crates/ui/src/back_pill.rs |
| back pill | padding ratio, fill alpha | 0.6, 0.55 | same | `theme.back_pill.pad_ratio`, `fill_alpha` |
| back pill | chevron arm, stroke, ink alpha | 0.28, 0.12, 0.95 | same | `theme.back_pill.chevron_arm`, `chevron_stroke`, `ink_alpha` |
| icon | stroke width | 2.5 | 2.5 | `theme.icons.stroke` |
| key hint bar | radius | pill | pill | code, crates/ui/src/key_hints.rs |
| key hint bar | cap padding, cap gap, cell gap, bar padding | 28, 12, 36, 24 | same | `theme.key_hints.cap_pad`, `cap_gap`, `cell_gap`, `bar_pad` |
| key cap | radius | 12 | 12 | `theme.key_hints.cap_radius` |
| on screen keyboard key | radius | 28 percent of the key height | same | `theme.keyboard.radius_ratio` |
| on screen keyboard key | rest fill, tone fill, label alpha | 0.09, 0.24, 0.95 | same | `theme.keyboard.rest_alpha`, `tone_alpha`, `ink_alpha` |
| on screen keyboard key | label ratio, glow ratio | 0.42, 0.3 | same | `theme.keyboard.label_ratio`, `glow_ratio` |
| widgets layout | small radius | 3 | 3 | `theme.spacing.small_radius` |
