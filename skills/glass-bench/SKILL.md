---
name: glass-bench
description: Build and review UI with glass_bench, the wgpu and winit glass UI crates for TV, tablet, phone and kiosk apps. Load it before writing or reviewing any code that depends on `glass_bench` or its crates (glass_bench_core, glass_bench_render, glass_bench_ui, glass_bench_widgets), a screen, a component, a theme, navigation, input, focus or scrolling, and when checking UI code for drift from the shared parts.
---

# glass_bench

One rule: a UI concern lives once in glass_bench, with a test. An app screen composes parts and never copies them. Read `docs/parts.md` in the glass_bench checkout for the full index, and the examples named below for working code.

## 1. Which layer an app writes against

Dependencies point down: widgets over ui over render and core. An app takes the facade `glass_bench` and a screen is written against `glass_bench::widgets`.

| crate | holds | an app uses it for |
|---|---|---|
| `glass_bench_core` | logic, no drawing: `Rect`, `Color`, `Scale`, `Scroller`, `NavStack`, `KeyMap`, `FocusGrid`, `Gestures`, `TextField`, `SettingsModel` | state, navigation, input; always |
| `glass_bench_render` | `Painter`, `Renderer`, `Quality`, `TextEngine`, `governor::Ladder` | the window loop and stills; custom painting |
| `glass_bench_ui` | `Theme`, `Skin`, `Look`, parts drawn on the painter | themes; a painted part inside a custom area |
| `glass_bench_widgets` | the value tree: `Tree`, `Ui::frame`, `Responses`, `Query`, `Harness` | the default for every screen |
| `glass_bench_svg` | svg icons through `SvgImage` | icons from files |
| `glass_bench_soft` | CPU rasteriser | no GPU targets |
| `glass_bench_uefi` | firmware entry | boot screens |

Facade features: `bundled-fonts` (off by default, no font is bundled otherwise), `hdr`, `dolby_vision`, `kit` (stills and headless capture), `check`, `winit` (window and key helpers), `layer-shell` (Wayland bars and overlays through `layer_run`, with touch, IME and clipboard through `WindowApp`; a process that opens popups on demand keeps one `layer_run::Warm` and passes it to `run_warm`), `session-lock` (lock screens through `lock_run`), `noop` (a renderer with no GPU), `serde`.

Default: build the screen as a `Tree` each frame from your model and read `Responses` back. Drop a layer only for content that is not UI: a painted area inside a widgets screen is `Tree::custom(id, w_dp, h_dp)` and you paint into the rect it returns with the `Painter`. Never run a second UI beside the tree.

## 2. Pick the component

Every public module of core, ui and widgets has a row. The scene is where the gallery shows it. Read the module before you write anything like the thing in the last column.

| module | what it gives | gallery scene | never |
|---|---|---|---|
| `core::control` | `Control` and `ControlState`, what a screen test says about one control | `gallery.rs widgets_scene` | a private focus contrast check |
| `core::crawl` | `Crawl`, an endless line of items moving left that keeps items on screen in place when the feed changes | `gallery.rs crawl_scene` | a private ticker offset |
| `core::dialog` | confirm and choice dialog model, safe default focus | `gallery.rs dialog_scene` | a bool and an if let ladder for the open dialog |
| `core::flow` | `flex` and `grid` rect layout for painted components | `gallery.rs` | hand placed rect arithmetic |
| `ui::meter` | spectrum bars from levels | `gallery.rs meter_scene` | a private bar loop |
| `ui::feed_stack` | bottom anchored stack of fading rows | `gallery.rs` | a private fading list |
| `core::focus` | `FocusGrid`, directional focus with column memory, key repeat | `gallery.rs scroll_scene` | an arrow key handler over indexes |
| `core::geom` | `Rect` and `Color` | `gallery.rs gallery` | a private rect or colour type |
| `core::gestures` | `Gestures`: hover, tap, drag, long press, wheel, edge swipe | `gallery.rs scroll_scene` | mouse down and up bookkeeping in a screen |
| `core::idle` | idle clock | `gallery.rs gallery` | a private last input time |
| `core::input` | devices, events, commands, IME | `gallery.rs input_scene` | matching raw window events in a screen |
| `core::keyboard` | on screen keyboard model with layouts | `gallery.rs keyboard_scene` | a private key grid or text entry popup |
| `core::keymap` | `KeyMap<A>`: triggers to the app's actions, default Back | `gallery.rs scroll_scene` | a match on key codes per screen |
| `core::motion` | springs, tweens, easing, reduced motion | `gallery.rs gallery` | a literal duration or a private lerp |
| `core::nav` | `NavStack`, the one Back rule, focus and scroll restore | `gallery.rs scroll_scene` | a screen enum with its own back handling |
| `core::router` | `Surface`, `Hits`, the `router` functions: layers routed top first | `gallery.rs keyboard_scene` | an if let ladder over the open layer |
| `core::scale` | dp `Scale`, touch slop, `MIN_TOUCH_DP` | `gallery.rs gallery` | pixel sizes or a private density factor |
| `core::samples` | ring buffer of samples for live charts | `gallery.rs chart_scene` | a Vec trimmed by hand |
| `core::frame_clock` | frame interval window: fps, average and worst frame ms | `gallery.rs chart_scene` | a private fps counter |
| `core::repaint` | repaint now or after a delay, how long a loop may sleep | `gallery.rs chart_scene` | redrawing every frame |
| `core::prelude` | alloc types and libm maths for no_std builds | `gallery.rs gallery` | std only maths in core |
| `core::scroll` | `Scroller`, `ScrollTarget` anchor, trailing inset, overscroll, inertia | `gallery.rs scroll_scene` | a private scroller or an offset float |
| `core::settings` | `SettingsModel` rows, search, deep links, `layout_for` | `gallery.rs settings_scene` | a hand built list of preference rows |
| `core::text_field` | `TextField`: caret, selection, IME, clipboard hooks | `gallery.rs input_scene` | a String with a caret index |
| `core::text_focus` | `TextFocus`, one keyboard owner | `gallery.rs keyboard_scene` | a focused flag per field |
| `core::text_touch` | touch caret placement, long press selection | `gallery.rs input_scene` | tap handling inside a field |
| `core::transfer` | transfer function ids | `gallery.rs gallery` | gamma constants in an app |
| `ui::back_pill` | labelled Back pill, 44 dp target | `gallery.rs scroll_scene` | a bare arrow glyph as Back |
| `ui::avatar` | round image with a ring from width, colour and gap tokens | `gallery.rs avatar_scene` | hand drawn ring around a circle crop |
| `ui::header_bar` | leading, centre title and trailing slots in one bar | `gallery.rs header_bar_scene` | per screen title row maths |
| `ui::badge` | label with dot or icon mark at any corner of a rect, or a start and end pair | `gallery.rs badge_scene` | hand placed overlay pills on thumbnails |
| `ui::card` | card | `hello.rs main` | a rounded rect plus text per card |
| `ui::chart` | line and bar charts | `gallery.rs chart_scene` | polylines drawn by hand |
| `ui::components` | glass panel, pill focus, tabs, button, message, skeleton, toast, backdrop gradient | `gallery.rs gallery` | a private button or panel painter |
| `ui::dialog` | panel frame, scrim, dialog | `gallery.rs dialog_scene` | a dark rect over the screen |
| `ui::input` | text input component and measure trait | `gallery.rs input_scene` | a field painted from a String |
| `ui::keyboard` | key painter and board painter | `gallery.rs keyboard_scene` | a private on screen keyboard |
| `ui::list` | virtualised list, columns, scroll state, row hook, tile cell | `gallery.rs list_scene` | a loop over every item behind a clip |
| `ui::lit_glow` | lit card fill from intensity 0 to 1 | `gallery.rs plan_scene` | an alpha fill that ignores quality |
| `ui::room_tile` | floor plan tile placed from plan units | `gallery.rs plan_scene` | private plan to pixel maths |
| `ui::image_card` | title and meta over an image on a scrim, plus `accent_button` | `gallery.rs image_card_scene` | hand drawn overlay text and accent buttons |
| `ui::glyphs` | outline glyphs for source and settings kinds | `common/parts.rs levels_scene` | an icon font or per screen icon drawing |
| `ui::levels` | signal bars and bar columns | `common/parts.rs levels_scene` | stacked rects for a level meter |
| `ui::parts` | named part styles of a theme with selected, hover and focus variants | `common/widgets_scene.rs components_scene` | a per screen style struct |
| `ui::scene_parts` | radial glow backdrop, dimmed blurred backdrop, ink fade, cover layers | `common/parts.rs levels_scene` | a full screen image under a black overlay |
| `ui::key_hints` | a row of key caps with labels, dropped from the end when narrow | `common/parts.rs key_hints_scene` | a static string of key names |
| `ui::qr` | QR modules painted as whole pixel cells | `gallery.rs gallery` | a QR image made in the app |
| `ui::scroll_view` | clipped scroll area, fades, bar | `gallery.rs scroll_scene` | a clip rect with an offset |
| `ui::segmented` | segmented control | `gallery.rs segmented_scene` | two buttons that look joined |
| `ui::settings_list` | `SettingsView`: category column or stack | `gallery.rs settings_scene` | a private settings screen |
| `ui::slider` | slider and stepper | `gallery.rs controls_scene` | a drag handler on a rect |
| `ui::styling` | which token styles each aspect of each painted component | `styling_table.rs main` | a literal in a painter |
| `ui::theme` | `Theme`, `Skin`, tokens, `FrameStyle` | `gallery.rs gallery` | colour literals or a second theme file |
| `ui::transport` | player transport: seek track with marks, knob, times | `gallery.rs transport_scene` | a private progress bar with a knob |
| `ui::icons` | transport icons from wedges, bars and rings | `gallery.rs transport_scene` | pasted glyph characters |
| `ui::epg` | guide grid cells: programme block, time tick, now line, channel logo | `gallery.rs epg_scene` | a private grid of timed blocks |
| `ui::toast` | `ToastStack` | `gallery.rs toast_scene` | a private timed popup |
| `ui::texture_cache` | `TextureCache`: byte budgeted LRU of uploaded images | `gallery.rs gallery` | an app side image cache |
| `ui::fps_overlay` | render fps plate drawn last in a corner | `gallery.rs chart_scene` | fps text drawn per screen |
| `ui::effects` | effect stacks per surface state, with the quality ladder | `gallery.rs widgets_scene` | shadow or glow baked into a widget |
| `ui::look` | `Look`: surface slots, cinema, flat and neon, glass rows | `gallery.rs widgets_scene` | per widget style structs |
| `widgets::boxes` | box styles on tree nodes: padding, margin, aspect, inset, auto fill | `common/widgets_scene.rs components_scene` | sizing a node by hand after layout |
| `widgets::components` | app bar, search box, nav list, tabs, media card, hero, stat panel, cover card | `common/widgets_scene.rs components_scene` | the same card or bar rebuilt per screen |
| `widgets::hit` | grows small controls' hit areas without overlap | `common/widgets_scene.rs components_scene` | padding a control to make it tappable |
| `widgets::parted` | theme parts on tree nodes, rich runs, windowed tiles | `common/widgets_scene.rs components_scene` | colours and sizes set per screen |
| `widgets::drawer` | full height left column panel over `Tree::dialog` | `gallery.rs drawer_scene` | a hand placed side panel |
| `widgets::harness` | `Harness`: scripted input and a fake clock | `gallery.rs widgets_scene` | sleeping in a test |
| `widgets::id` | `Id` from a path and a key | `gallery.rs widgets_scene` | index based ids that change with the data |
| `widgets::layout` | measure then place containers in dp, wrapped labels | `gallery.rs widgets_scene` | x, y, w, h arithmetic in a screen |
| `widgets::response` | `Response` per widget, the frame's `Responses` | `gallery.rs widgets_scene` | callbacks or shared flags |
| `widgets::settings` | settings screen from widgets over `SettingsModel`, two panes on wide windows | `gallery.rs widgets_scene` | settings rows rebuilt as nodes |
| `widgets::tree` | the `Tree` builder arena | `gallery.rs widgets_scene` | a second retained UI tree |
| `widgets::ui` | `Ui::frame`: input routing, animation, field geometry | `gallery.rs widgets_scene` | an event loop that routes input by hand |

### Tree builders and modifiers

| group | names |
|---|---|
| containers | `col` `row` `stack` `grid` `wrap` `scroll` `dialog` `toasts` `vlist` `spacer` |
| content | `label` `badge` `button` `toggle` `slider` `segmented` `stepper` `field` `card` `list_row` `panel` `toast` `progress` `custom` `chevron` `dot` `tile` `mark` `busy` `meter` `scroll_indicator` |
| size | `w` `h` `size` `min_w` `min_h` `max_w` `max_h` `pad` `pad_xy` `gap` `flex` `expand` `align` |
| look | `role` `tint` `selected` `disabled` `scrim` `wrap_lines` |
| focus | `default_focus` `focus_group` `order` `dismissable` |

`Space` is `None Xs Sm Md Lg`. `Role` is `Body Title Hint Button Display`. `Align` places children on the cross axis (`Stretch` fills it). Always end a container with `end`.

## 3. Navigation

- One `NavStack<Screen>` owned by the app. The app pushes and pops; a screen never reaches into another.
- Back goes only through `NavStack::back`. Escape, the remote Back, a pointer back and `Gesture::EdgeSwipeBack` all call it. It closes the on screen keyboard first, then pops, then returns `BackOutcome::Exit` at the root for the app to decide.
- Layered screens (dialog over screen over base) are `Surface` implementations passed top first to the `router` functions.
- App actions are a `KeyMap<A>`: one `dispatch` serves keyboard, remote and pointer. A Back with no binding returns `Dispatch::Back`.
- `TextFocus` is the one keyboard owner. Never keep a focused flag in a field.
- A pop returns the focus and scroll position of the screen below (`remember` and the `Popped` event).
- Hover never scrolls and never moves focus under a stationary cursor. A tap activates with no hover first.

## 4. Layout

- dp everywhere. `Scale::fit(window_w, window_h, design_h, min_w)` makes the scale; `Scale::min_touch()` is `MIN_TOUCH_DP`, 44 dp, from the touch target minimums of Android Material, Apple HIG and WCAG 2.5.8, quoted in the `ui::room_tile` row of `docs/parts.md`. Every tap target is at least that.
- Measure, then place. Use containers, not coordinates. Gaps and padding are `Space` tokens, never numbers.
- `flex(1.0)` shares leftover space, `wrap` breaks rows, `scroll` scrolls a column.
- A long list is `vlist(id, count, row_dp, window)` with the window from `Query::window`, so only visible rows are built. A 5,000 row list costs the same as a 40 row one.
- Phone and wide split: `layout_for` in the settings model and `SettingsView` give columns on a wide landscape window and a stack otherwise. Do the same for your own screens off the window width in dp.
- The safe area is `Ui::safe`, set from the platform insets; the tree keeps content inside it.
- Scroll anchor: `ScrollTarget` is one fraction, default 0.35. Focus follows to that line and the last row reaches it through the trailing inset.
- `Gestures` classes and slop come from `Scale` (`touch_slop`, `pointer_slop`). Do not invent thresholds.
- A size in px or a literal duration in ms is a review failure.

## 5. Theming

- `Theme::cinema()` is the dark default, `Theme::daylight()` the light one. `Look` presets (`Look::cinema`, `Look::flat`, `Look::neon`) pick surface slots. Themes are Rust only: set `Theme` fields, `theme.palette`, `theme.parts`, frame overrides and `look.set`.
- `theme.frame` (`FrameStyle`) and the `Framed` overrides are the one place radius, padding and gap come from. A new component adds a `Framed` entry.
- Colours come from the theme: the theme colours and `theme.palette`, read with `theme.color("error")`. Never a `Color` literal for chrome or text.
- The global default is `set_default_theme`. Tests use `with_default_theme` so they do not leak.
- Quality ladder: `Quality` levels, stepped by `governor::Ladder` from frame times. Every part honours reduced motion and the low power path, so use the parts rather than your own animation.
- HDR is the `hdr` feature; do not branch on it in a screen.
- Effects (glow, shadow, blur) are applied by surface slot in `ui::effects`, never baked into a widget.

## 6. Update glass_bench or build in the app

Ask in this order:

1. Does a row in the component table cover it?
2. Does it name an app, a provider or a media item, or could two screens of any app use it?
3. Is it app content, or a shared part that is wrong?

| answer | do |
|---|---|
| a part covers it | Use it. If a variant is missing, extend the part with a tokenised option. The API change is additive. |
| no part, and it is a generic UI concern (scrolling, Back, a slider, a list row, an empty state, a floor plan tile) | Add it to glass_bench first: logic in `core`, drawing in `ui` or `widgets`, with tests, a gallery scene, a row in `docs/parts.md`, and `scripts/check-parts.sh` green. Publish a head to the fork, then the app repins in one change and uses it. An agent in an app that finds a missing part files an issue for glass_bench and writes no private copy. |
| app content or domain painting (a video frame, a spectrogram, a map, album art, a chart of the app's own data) | Build it in the app with `Tree::custom` and the `Painter`. Read sizes and colours from the theme. Same tests: layout at 1280x720, 1920x1080, 390x844 and 412x900, and the screen audit. |
| it exists but is wrong (a token, a clipped label, a contrast failure) | Fix it in glass_bench. Never override it in the app. |

There is no count of how many apps need a thing. The test is genericity (no app or domain name in it) and whether a part already exists.

## 7. Testing and review

- `Harness` drives a screen headless: scripted keys, taps, touch taps, wheel, text, IME, Back and a fake clock. Assert on `Responses`, not on pixels.
- The screen audit in `glass_bench_check` (the `check` feature): `audit(...).assert_clean()` finds overlaps, clipping, contrast over the real background, truncation, mid word wraps and tiny targets. An allow takes a reason.
- Stills with the `kit` feature at 1280x720, 1920x1080, 390x844 and 412x900, headless, never on the user's display:

```
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json __EGL_VENDOR_LIBRARY_FILENAMES=/nonexistent cargo run -p glass_bench --example gallery -- out
```

- Gates in the glass_bench checkout: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features -- --test-threads=1`, `scripts/check-parts.sh`, `scripts/check-duplicates.sh`, `scripts/check-skill.sh`.

Review rejects:

- a private scroller, list row, toast, dialog or settings screen
- a Back that does not go through `NavStack::back`
- a `Color` literal, a literal px or ms, a private radius, pad or gap
- a second theme file or a style struct per widget
- a hover that scrolls or moves focus
- an `egui` import or any other UI toolkit
- a text field that is not `TextField` behind `TextFocus`
- effects baked into a widget
- a missing 390x844 still
- a copy of a part that exists in `docs/parts.md`

## 8. A minimal screen

Working code to copy from, all compiled by `cargo build --examples`: `crates/glass_bench/examples/minimal.rs` the smallest tree and frame, `kiosk.rs` remote keys and a long list, `phone.rs` a settings screen with a text field, `hello.rs` the shortest painter use, `gallery.rs` every part. The screen from `minimal.rs`:

```rust minimal.rs
fn screen(t: &mut Tree, r: &Responses, m: &mut Model) {
    let (autoplay, volume) = (Id::new("autoplay"), Id::new("volume"));
    if r.changed(autoplay) {
        m.autoplay = r.value(autoplay) > 0.5;
    }
    if r.changed(volume) {
        m.volume = r.value(volume);
    }
    t.col().gap(Space::Md).pad(Space::Lg).align(Align::Stretch);
    t.label("Minimal").role(Role::Title);
    t.panel().gap(Space::Sm);
    t.list_row(Id::new("r1"));
    t.label("Autoplay").flex(1.0);
    t.toggle(autoplay, m.autoplay);
    t.end();
```
