# Parts index

Every public module of `glasswork_core`, `glasswork_ui`, `glasswork_widgets` and `glasswork_game`, one line each, with the gallery scene that shows it and the test files that cover it. `scripts/check-parts.sh` fails CI when a module is missing here, has no test, names an example or scene that does not exist, or when this table lists a module that is gone.

A UI concern lives once in core or ui, with a test. An app screen composes these parts and does not copy them. See [app-guide.md](app-guide.md).

Columns: module, crate, what it is, example file and scene function, test files (paths inside the crate, `self` for tests in the module itself).

## Game parts

These live in `glasswork_game`, plain logic over `glam` 0.33 types with no ECS dependency. Physics is behind the `physics` feature (rapier3d 0.36.1, Apache-2.0, released October 2026, pure Rust, so it builds for desktop, Android, iOS and wasm).

| module | crate | what it is | shown in | tests |
|---|---|---|---|---|
| `anim` | game | `Animator` runs a `Graph` of states over plain data: transitions on named inputs with fade times, a blend by one input with matched phase, named cues in a clip; `samples()` gives clip, time and weight for `glasswork_3d::Mixer::hold`, and `BoneMask` with `Mixer::layer_on` limits a layer to some bones | gallery.rs anim_scene | tests/anim.rs |
| `controls` | game | `Controls` turns `core::keymap` triggers and sticks into held actions, movement and look vectors and trigger pulls, with a binding mode and rebinding at run time, `TouchStick` is an on screen stick drawn with `ui::components::touch_stick` | gallery.rs stick_scene | tests/controls.rs |
| `pads` | game | `PadHub` gives each pad a player and writes its buttons, sticks and triggers into that player's `Controls`, from `PadEvent`s any platform or script can feed | gallery.rs stick_scene | tests/pads.rs |
| `gamepad` | game | `Pads` (feature `gamepad`, gilrs 0.11, desktop only) feeds a `PadHub` from connected gamepads | gallery.rs stick_scene | tests/gamepad.rs |
| `mobile_pads` | game | `android_key_event`, `android_motion_event` and `ios_snapshot_diff` map Android AOSP key and axis codes and iOS GameController snapshots onto `PadEvent`s | gallery.rs stick_scene | self |
| `pads_log` | game | `log_line` formats a pad event with its device id and player for headless logs | gallery.rs stick_scene | self |
| `pads_feed` | game | `feed_pending` drains queued `PadEvent`s into a `PadHub` and returns one log line per event | gallery.rs stick_scene | self |
| `android_pads` | game | `AndroidPads` queues key, motion and disconnect events from the Android bridge and drains them into a `PadHub` (feature `gamepad`) | gallery.rs stick_scene | self |
| `ios_pads` | game | `IosPads` diffs iOS GameController snapshots into `PadEvent`s and polls them into a `PadHub` (feature `gamepad`) | gallery.rs stick_scene | self |
| `assets` | game | `ModelAsset` and `TextureAsset` (feature `assets`): loaders for `assets_manager` 0.13.11 (MIT OR Apache-2.0), which gives the cache, handles, folder, embedded and zip sources and hot reload (folder only, off on wasm and in zips). No background loading call (load on your own thread, the cache is Send) and no unload call (drop a `make_child` cache). On wasm only `TextureAsset`, since `glasswork_3d` does not build there | gallery.rs assets_scene | tests/assets.rs |
| `level` | game | `Level` (feature `level`): a TOML tile grid into solid `Block`s and named marks, unknown tiles and keys refused | gallery.rs level_scene | tests/level.rs |
| `camera` | game | `Camera::step(rig, subject, dt, cast)` gives a `Shot` (eye, target, up, fov_y): frame rate independent `Smoothing`, `cut`, and collision through a caller cast `fn(from, to, radius) -> Option<f32>` (free distance) that pulls the eye in at once and releases it at `Smoothing::release` | gallery.rs camera_scene | tests/rigs.rs |
| `physics` | game | `Physics` (feature `physics`): static boxes, falling boxes with continuous collision, capsule characters that `walk`, fixed `step` with `advance(dt)`, interpolated `pose`, and `cast` for `Camera::step` on the same world | gallery.rs physics_scene | tests/physics.rs |
| `rigs` | game | `Orbit`, `Follow`, `FirstPerson`, `ThirdPerson`, `Side`, `TopDown`, each a `Rig` over a `Subject` (position, rotation, forward is -Z) | gallery.rs camera_scene | tests/rigs.rs |
| `particles` | game | `Emitter` with a seeded `Burst` of particles: gravity, cone spread, size and colour over life, deterministic per seed | gallery.rs particles_scene | tests/particles.rs |
| `audio` | game | `Audio` (feature `audio`, rodio 0.23, MIT OR Apache-2.0, maintained 2026-12-02; cpal backend so desktop, Android, iOS and wasm; kira 0.12 was rejected as less maintained than rodio at the time): generated tones for rolling, jump, pickup, bumper, finish, hurt, checkpoint and stomp, a looping music track, separate effect and music volumes, and a silent fallback that records triggers when no audio device opens | gallery.rs audio_scene | self |
| `store` | game | `Store` (feature `store`): `get`, `set`, `list` and migration over redb 5.0.1 (MIT OR Apache-2.0, updated 2026-12-02; pure Rust, so desktop, Android and iOS), values as JSON, schema version in a meta table, with `open_in_sandbox` for tests | gallery.rs store_scene | tests/store.rs |

## Render parts

These live in `glasswork_render` unless the row names another crate, not in the core, ui or widgets table below.

| part | what it is | shown in | tests |
|---|---|---|---|
| keyed rect holes | `Renderer::set_holes(&[(id, rect)])` clears each rect to transparent black through a scissored replace draw before the UI, so a native view behind the window shows through while the UI drawn over it stays; rects are clipped to the surface by `hole_scissor`, an empty list changes nothing, and with a hole list the renderer skips render scale and MSAA like the video layer | common/parts.rs holes_scene | crates/render/tests/holes.rs |
| 3D view under the UI | `scene_view::SceneView` in `glasswork` (feature `scene3d`): `draw(&mut renderer, &viewer, window)` renders a `glasswork_3d::Viewer` into its own texture and hands it to the renderer as the layer under the UI, resized with the window; when GPU memory is short the scene is drawn smaller (`detail()`) so the UI keeps room, and after an error no stale picture is left; `renderer_mut()` reaches the `Renderer3d` for stages, `release` gives the memory back | showcase_3d, games_demo | crates/glasswork/tests/scene_view.rs |
| scene audit | `glasswork_check` (facade feature `check`, no GPU): pure helpers `overlaps`, `overlapping_pairs`, `outside`, `contrast`, `contrast_ok`, `effective_background`, `tap_target_ok`, `wrap_report`, `words_split_mid_word`, and `audit(&mut renderer, &painter, &Screen)` returning a `Report` of Overlap, Clipped, LowContrast, Truncated, MidWordWrap and TinyTarget findings; `assert_clean()` panics with one message, `allow(kind, label, reason)` prints the reason it used; use it for a screen test instead of a private overlap check | crates/glasswork/tests/gallery_audit.rs | crates/check/tests/check.rs |
| svg icons | `glasswork_svg` (std only, not a dependency of core, paint, ui or soft): `SvgImage::parse(bytes, SvgColor::Mono or Own)` keeps the usvg tree with text and images refused, `painter.svg(uploader, &mut SvgCache, &svg, rect, SvgFit, tint)` rasterises on a miss at the device pixel size (rect times the painter's current scale) and draws one `Painter::image` quad; cache key is content hash plus pixel size, other sizes of the same content are dropped on the next miss, `evict_unused` frees what the frame skipped, the byte budget is given by the caller; `SvgSlot` (`cache.slot`, `painter.svg_slot`) keeps the texture and the last fit per icon so a hit does no hash and no map lookup, and a size change or an eviction marks it stale so the next call refreshes it; `Renderer` and `Soft` implement `TextureUpload` | common/parts.rs svg_scene | crates/svg/tests/cache.rs crates/svg/tests/raster.rs |

| module | crate | what it is | shown in | tests |
|---|---|---|---|---|
| `control` | core | what a screen test says about one control: label, sibling group, rect and `ControlState` (focused, hovered, pressed, active); `Ui::controls()` in widgets lists them for a built tree | gallery.rs widgets_scene | self |
| `dialog` | core | confirm and choice dialog model with safe default focus | gallery.rs dialog_scene | self |
| `focus` | core | directional focus grid with column memory, key repeat | gallery.rs scroll_scene | self |
| `geom` | core | Rect and Color | gallery.rs gallery | self |
| `flow` | core | rect level flex and grid for painted components: `flex(area, &FlexStyle, &[Item])` and `grid(area, &GridStyle, &[GridItem])` return `Rect`s (direction, wrap, grow, shrink, gap, justify, align, order, margins, min and max, aspect, percent, absolute, px fr auto minmax tracks, spans, named areas, auto placement), pure f32, no_std; `Feature::ALL` lists what is covered; `Memo` keeps the last solve and reruns only when its input value changes, for per frame callers; `cargo run -p glasswork --example layout_rects -- chips 390 844 --json` prints rects | gallery.rs transport_scene | tests/flow.rs |
| `gestures` | core | pointer classifier: hover, tap, drag, long press, wheel, edge swipe | gallery.rs scroll_scene | self |
| `idle` | core | idle clock | gallery.rs gallery | self |
| `input` | core | devices, events, commands, IME | gallery.rs input_scene | src/input_tests.rs tests/input_routing.rs |
| `keyboard` | core | on screen keyboard model with key layouts | gallery.rs keyboard_scene | self |
| `keymap` | core | per screen table of triggers to app actions, default Back | gallery.rs scroll_scene | self |
| `motion` | core | springs, tweens, easing, reduced motion | gallery.rs gallery | self |
| `nav` | core | screen stack, the one Back rule, focus and scroll restore | gallery.rs scroll_scene | self |
| `router` | core | hit registry and routing of commands to the top layer | gallery.rs keyboard_scene | self |
| `scale` | core | dp scale, touch slop, minimum touch target | gallery.rs gallery | self |
| `samples` | core | ring buffer of samples for live charts | gallery.rs chart_scene | self |
| `crawl` | core | endless line of items moving left: `step(view, distance, next)` drops what left the view and asks `next` for items until the view is full, items on screen keep their place when the feed changes | gallery.rs crawl_scene | self |
| `frame_clock` | core | frame interval window giving fps, average and worst frame ms | gallery.rs chart_scene | self |
| `repaint` | core | repaint requests, now or after a delay, and how long a loop may sleep | gallery.rs chart_scene | self |
| `prelude` | core | alloc types and libm float maths for no_std builds | gallery.rs gallery | self |
| `scroll` | core | scroller, anchor rule, leading and trailing insets so the last row reaches the anchor line, overscroll, inertia, snapshot, one page per swipe, flick or wheel turn (`set_page`, `page_by`), a start offset set before the content is known (`start_at`) | gallery.rs scroll_scene | self tests/scroll_insets.rs |
| `settings` | core | settings rows, search, deep link paths | gallery.rs settings_scene | self |
| `text_field` | core | text, caret, selection, IME, clipboard hooks | gallery.rs input_scene | src/text_field_tests.rs |
| `text_focus` | core | one keyboard owner, keyboard requests | gallery.rs keyboard_scene | self |
| `text_touch` | core | touch caret placement and long press selection | gallery.rs input_scene | self |
| `transfer` | core | transfer function ids | gallery.rs gallery | self |
| `avatar` | ui | round image with an optional ring: `avatar_layout` insets the square image by ring width plus gap through `core::flow`, ring width, colour and gap from `theme.avatar` tokens with defaults from the card edge ring and accent | gallery.rs avatar_scene | tests/avatar.rs |
| `back_pill` | ui | labelled Back pill, 44 dp target | gallery.rs scroll_scene | tests/scroll_nav.rs |
| `badge` | ui | small label with an optional dot (with halo) or icon mark at any `Corner` of any rect (`corner_badge`), or a start and end pair on one edge that never overlap (`badge_pair`, `badge_pair_layout`); size from measured text, dimensions from `theme.badge` tokens with defaults from the theme scale | gallery.rs badge_scene | tests/badge.rs |
| `card` | ui | card | hello.rs main | tests/components.rs |
| `texture_cache` | ui | byte budgeted LRU of uploaded textures over `TextureUpload`, refuses what the device side limit or the budget cannot hold | gallery.rs gallery | self |
| `chart` | ui | line and bar charts, stacked series with a counting y axis and hover or tap tip (`ChartData::stacked`, `Tree::chart`), bare filled sparkline (`sparkline`, `Tree::sparkline`) | gallery.rs chart_scene | tests/chart.rs |
| `components` | ui | glass panel, pill focus, tabs, button, message, skeleton, toast, backdrop gradient | gallery.rs gallery | tests/components.rs tests/adoption.rs |
| `dialog` | ui | panel frame, scrim, dialog | gallery.rs dialog_scene | tests/dialog.rs |
| `input` | ui | text input component and measure trait | gallery.rs input_scene | tests/text_input.rs |
| `keyboard` | ui | key layout, one measured key painter (`key`, `KeyTone`) and the board painter | gallery.rs keyboard_scene | tests/keyboard.rs |
| `list` | ui | virtualised list, columns, scroll state, row hook with options to skip the row fill and bar, tile cell | gallery.rs list_scene | tests/list.rs |
| `image_card` | ui | card with title and meta text over the bottom of an image on a scrim, laid out through `core::flow` at the `Framed::ImageCard` inset, title size from the width between `theme.image_card` bounds; also `accent_button` (in `components`), a filled button reading `theme.accent` and `theme.on_accent` | gallery.rs image_card_scene | tests/image_card.rs |
| `lit_glow` | ui | lit fill for a card: one radial glow from intensity 0 to 1 (`lit_glow`, `lit_level`), a flat fill when the quality profile has no glow, held still when the theme is reduced motion or the profile has no ambient motion, tokens in `theme.plan` | gallery.rs plan_scene | self |
| `room_tile` | ui | floor plan room tile: rect placed from plan units (`PlanPlacement::fit`, `place`), name, one hero value, status lines dropped from the bottom by what the tile height holds, focus ring and alarm ring with their own `theme.plan` tokens, radius, pad and gap from the `Framed::PlanTile` frame. The hit rect is never smaller than `Scale::min_touch` (`MIN_TOUCH_DP`, 44 dp: Android Material and Apple HIG minimum touch target guidance, WCAG 2.5.8 target size) | gallery.rs plan_scene | self |
| `glyphs` | ui | outline glyphs for source and settings kinds (`Glyph`, `glyph`, `glyph_badge`, `skip_badge`) | common/parts.rs levels_scene | self |
| `levels` | ui | signal bars, bar columns with a per column colour | common/parts.rs levels_scene | self |
| `parts` | ui | named part styles of a theme (`Parts`, `PartStyle`, `PartState`): layered state variants, set with `theme.parts.set` | common/widgets_scene.rs components_scene | self |
| `scene_parts` | ui | backdrop with radial glows, dimmed blurred backdrop, ink fade, cover image layers (`cover_layers`, one rounded `cover_image`), themed and coloured text lines, thumbnail inside a bubble | common/parts.rs levels_scene | self tests/scene_parts.rs |
| `meter` | ui | spectrum bars: bar count from the width and a target bar width, bar rects from levels | gallery.rs meter_scene | tests/meter.rs |
| `key_hints` | ui | a row of key caps with labels, dropped from the end when the area is narrow | common/parts.rs key_hints_scene | tests/key_hints.rs |
| `qr` | ui | QR code modules from text, painted as whole pixel cells on a white quiet zone | gallery.rs gallery | tests/qr.rs |
| `scroll_view` | ui | clipped scroll area, fades, bar (`scroll_bar` and `bar_fade` for an app that paints its own content, `edge_fades`), scroll controller | gallery.rs scroll_scene | tests/scroll_nav.rs |
| `segmented` | ui | segmented control, optionally stacked icon over label (`Segment::mark`, `SegmentedConfig::stacked`) and floating (`floating_bar` places it at the bottom centre, shadow from `theme.segmented.float_*`) | gallery.rs segmented_scene | tests/segmented.rs, tests/segmented_tabs.rs |
| `settings_list` | ui | settings list with category column or stack | gallery.rs settings_scene | tests/settings_list.rs |
| `slider` | ui | slider and stepper | gallery.rs controls_scene | tests/slider.rs |
| `styling` | ui | registry of every painted component with the token that styles each aspect, printed by `cargo run -p glasswork --example styling_table` (`--json`) | styling_table.rs main | tests/styling.rs tests/literals.rs |
| `theme` | ui | Theme, Skin, tokens, one `FrameStyle` (radius, pad, gap, border, min height) every framed component resolves through `Framed` overrides, the global default theme (`set_default_theme`, `with_default_theme` for tests), `with_frame_override` and `with_frame_override_all` | gallery.rs gallery | tests/themes.rs tests/frame.rs tests/default_theme.rs tests/frame_theme.rs |
| `transport` | ui | player transport parts: seek track with marks and knob (`seek_bar`, `seek_knob`, `seek_times`), round chip with rest, open and focus states (`chip`, `chip_label`), level bar, scrub bubble (`bubble_rect`, `bubble`), subtitle caption with plate (`caption`, `caption_plate`) | gallery.rs transport_scene | self |
| `header_bar` | ui | header bar with a leading slot, a centred title slot that takes the rest and a trailing slot, placed by `core::flow`; height, pad, gap, title size and fill from `theme.header_bar` tokens with defaults from the tab scale | gallery.rs header_bar_scene | tests/header_bar.rs |
| `icons` | ui | transport icons drawn from wedges, bars and rings; like and liked are one closed heart path (`HEART_PATH`, 24 unit grid) flattened by `Path::flatten` at a tolerance derived from the painter scale, filled by `Painter::fill_path` and stroked by `Painter::stroke_path` with a width that is a fixed fraction of the icon box; chosen over an svg slot because `glasswork_svg` pulls resvg and std into `ui`, which must stay no_std for the UEFI build (`icon`, `Icon`, `ICONS`) | gallery.rs heart_scene | self |
| `epg` | ui | guide grid cells: programme block with progress and focus, time tick, now line, channel logo (`channel_logo`, cover cropped image on a plate), text underline (`text_underline`) | gallery.rs epg_scene | self |
| `toast` | ui | toast stack | gallery.rs toast_scene | tests/toast.rs |
| `feed_stack` | ui | bottom anchored stack of fading rows, each an optional image, a title line and body lines with its own lifetime; the count that fits comes from the area and theme line heights, spring fade in and out (snaps under reduced motion), text cut with an ellipsis at the width | gallery.rs feed_scene | tests/feed_stack.rs |
| `fps_overlay` | ui | render fps plate drawn last in a screen corner, from `FrameClock` times | gallery.rs chart_scene | tests/fps_overlay.rs |
| `effects` | ui | effect stacks per surface state, blend, expand with the painter profile as the quality ladder | gallery.rs widgets_scene | tests/effects.rs tests/parity.rs tests/look_surfaces.rs |
| `look` | ui | surface slots, cinema flat and neon looks, glass rows (`glass_row_style`, `Look::with_glass_rows`: tinted ringed rest, paper fill for the active row, ink text on the focus fill through `focus.text_flip`), lit rim (`theme.glass.rim_*`) and inner shadow for fields and tiles (`theme.glass.inner_shadow_*`, `recessed`), both off by default | common/parts.rs glass_scene | tests/effects.rs tests/look_surfaces.rs |
| `boxes` | widgets | box styles a tree node carries over `core::flow`: padding, margin, gaps, aspect, inset, justify, shrinking, least share and auto fill columns | common/widgets_scene.rs components_scene | self |
| `components` | widgets | app screen pieces built on `Tree` and styled by theme parts: app bar, icon and action buttons, search box, nav list, tab strip, person row, tag, section title, media card, hero, stat panel, cover card | common/widgets_scene.rs components_scene | tests/components.rs |
| `drawer` | widgets | full height left column panel over `Tree::dialog`: title, sub line, header meter, scrolling body on the shared scroller with the end anchor, optional scrim, Back and scrim tap close, focus trap, glide in and out, width from `theme.panel.drawer_*` tokens | gallery.rs drawer_scene | tests/drawer.rs tests/alloc.rs |
| `harness` | widgets | headless driver with scripted input and a fake clock | gallery.rs widgets_scene | tests/input.rs tests/text_field.rs tests/dialog.rs tests/toast.rs |
| `hit` | widgets | grows small controls' hit areas to their least size without taking a neighbour's room, and the distance used to pick the nearer one | common/widgets_scene.rs components_scene | self |
| `id` | widgets | u32 widget ids from a path and a key | gallery.rs widgets_scene | self |
| `layout` | widgets | measure then place containers in dp, wrapped labels through break_lines | gallery.rs widgets_scene | tests/layout.rs |
| `parted` | widgets | tree nodes styled by named theme parts (`part`, `text`, `rich`, `picture`, `svg`, `named`, with selected, hover and focus variants) and the windowed tile grid (`tiles`, `Tiles`) | common/widgets_scene.rs components_scene | self tests/components.rs |
| `response` | widgets | per widget Response and the frame's Responses | gallery.rs widgets_scene | tests/input.rs |
| `settings` | widgets | settings screen from widgets over the core settings model, two pane layout on wide windows (`set_columns`), tinted icon tiles (`Tree::tint`) with the app's drawn glyph (`set_glyphs`, `Tree::glyph_tile`), active row (`Tree::selected`) | gallery.rs widgets_scene | tests/settings_parity.rs tests/settings_columns.rs |
| `tree` | widgets | per frame node arena builder, toasts, dialogs, lists, scroll indicator, app driven scroll offset (`scroll_offset`), pill badge (`badge`), scaled tile (`scaled`), label size override (`text_size`), label roles (body, hint, title, button, display, caption) with an optional tint, signal meter glyph (`meter`, `meter_lit`), busy dots and indeterminate bar (`busy`, `progress_busy`), read-only stepper with done cells (`stepper`), menu rows with a mark column, accelerator and submenu arrow (`menu_row`, `menu_title`, `separator`), meters of N cells (`cells`), square topped popups (`square_top`); compact density is theme data, see common/menu_scene.rs | gallery.rs widgets_scene | tests/layout.rs tests/alloc.rs tests/toast.rs tests/indicator.rs tests/label_roles.rs tests/stepper.rs |
| `ui` | widgets | Ui frame: input routing over core parts, anims, draw ops, field geometry, paged scrolls (`paged`, `Ui::page`, `Ui::page_by`), scroll restore (`Ui::start_scroll`), a slider drawn as a flat track when its part has a `_done` fill | gallery.rs widgets_scene | tests/paged.rs tests/input.rs tests/text_field.rs tests/dialog.rs tests/styling.rs |

## Checking a screen

Build the painter, then `audit(&mut renderer, &painter, &Screen::new(&painter, scale)).assert_clean()`. A text belongs to the smallest panel containing its anchor; over another panel it is an Overlap. Gradients count as their mean colour and blur as its tint. An `allow` needs a reason and is printed.

Give `Screen::controls` the list of `Control`s (widgets: `ui.controls()`) and the audit also judges states: a lit control needs 3:1 against the fill under it (HiddenState) and against its unlit siblings (SameLook). `audit_states` runs only those and the label contrast; `audit_change` compares one control before and after it is lit. `Screen::quality` says which effects the renderer draws: run it for every `Quality::ALL`. A glow or shadow over a control's face is a CoveredFace, so draw focus light with `Painter::halo` or `outer_glow`.
