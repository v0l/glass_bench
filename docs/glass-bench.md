# glass_bench design

`glass_bench` is a family of crates for a themeable wgpu UI: an instanced renderer, springs and tweens, a directional focus grid, pointer and key routing, and glass components driven by a `Theme`. It was extracted from an app in 2026 and has its own repository since. Nothing in it names an app, a provider or a media item. A guard test in `crates/core/tests` fails if a source file does.

## Crates and dependency direction

```
glass_bench_fonts            Inter and Noto bytes, nothing else
glass_bench_core             geometry, motion, focus, input, text field, Scale
glass_bench_render  -> core  renderer, painter, text, quality ladder, governor, kit, hdr
glass_bench_ui      -> core, render   theme, components, focus animation, layout helpers
glass_bench         -> all   facade that re-exports
```

| Crate | Holds | Dependencies and licences |
|---|---|---|
| `glass_bench_core` | `Color`, `Rect`, `Transfer`, `Scale`, `Spring`, `Ease`, `Crossfade`, `FocusGrid` with column memory, `Input`, `TextField`, `IdleClock` | `unicode-segmentation`, `serde` optional |
| `glass_bench_fonts` | Inter and the Noto subsets (SIL OFL), about 7.6 MB | none |
| `glass_bench_render` | `Gpu`, `Renderer`, `Painter`, `FontSet`, `TextEngine`, `Quality`, `governor::Ladder`, mips, analytic edge coverage, optional `tonemap` and `dovi`, `kit` helpers | `wgpu` 30, `glyphon` 0.12, `bytemuck`, `pollster`, `anyhow`, `log`, `png` and `dolby_vision` optional |
| `glass_bench_ui` | `Theme`, `Skin`, `FocusAnim`, glass panel, pill focus, tabs, button, pill, card, hero text, message, skeleton, toast, rail and list rects | core, render |
| `glass_bench` | re-exports and features | all of the above |

## Features

| Feature | Default | Effect |
|---|---|---|
| `bundled-fonts` | off | `FontSet::bundled()` and the default font set of `Renderer::new` carry Inter and the Noto fallbacks. Without it the caller passes fonts with `Renderer::with_fonts` |
| `hdr` | off | the `tonemap` module (CPU and GPU tone mapping, `HdrComposer`), `Renderer::set_hdr_output` working, `VideoLayer::draw_hdr` |
| `dolby_vision` | off | `dovi`: RPU parsing with the `dolby_vision` crate. Implies `hdr` |
| `kit` | off | `aa`, `frames`, `image_out`, `showcase`: deterministic frame sequences, layout box checks, PNG stills |
| `serde` | off | serde derives on `Transfer` |

### Decision: how `hdr` is gated

The renderer's video path is `VideoLayer::draw`, which is plain SDR and has no dependency on `tonemap`. Everything in the renderer that touches `tonemap` is the HDR output path: the `hdr_video` target, the `HdrComposer` and `VideoLayer::draw_hdr`. That code is behind `cfg(feature = "hdr")` in `renderer.rs`, with `hdr_path` fixed to false without it. Nothing needed to move out of `tonemap`, so the module is gated whole. `Renderer::set_hdr_output` stays always present and simply has no effect without the feature, so apps do not need their own cfg around it.

CI runs `cargo check` for the render crate with no features and with only `hdr`.

## Quality

`Quality` has three levels and `Quality::profile()` returns a `QualityProfile` per level: blur on, blur divisor and passes, shadow, glow, MSAA samples, anisotropy and mips. The renderer reads the profile of `Renderer::profile()`, which is the level's profile unless `Renderer::profile_override` is set:

- `blur` off skips the snapshot, every blur pass and the glass quads
- `shadow` off drops shadow quads, `glow` off drops glow quads
- `blur_divisor` and `blur_passes` size the blur chain
- `msaa_samples`, `anisotropy` and `mips` as named

`governor::Ladder` is the auto ladder: every interval is a multiple of the display refresh interval, set with `set_refresh_hz`. `Scale::fit(window_w, window_h, design_h, min_w)` turns dp into pixels. `Skin` is a `Theme` plus the pointer mode flag and is the first argument of every component.

## Theme

A `Theme` holds name, paper, ink and accent colours, `GlassTokens`, `FocusTokens`, `Radii`, `TypeScale`, `Spacing`, `MotionPreset` and a high contrast flag. `Theme::cinema()` is the dark look the library was extracted with, `Theme::daylight()` is a light theme that proves the seam. `Theme::with_reduced_motion(true)` makes every `FocusAnim` spring a snap. No global state lives in the crates: high contrast, pointer mode and reduced motion are fields of `Theme` and `Skin`.

## Lists

`ListMetrics::new(count, row_h, gap, overscan)` gives `visible(offset, viewport)`, `row_rect`, `hit` and `max_offset`, so only the rows on screen are built. `ScrollState` owns offset and velocity: feed it `Command::Scroll` from the input crate with `apply`, call `fling` with a release velocity, `follow_focus` after a `FocusGrid` move and `step(dt)` each frame. Fling decays exponentially and stops at the ends, `scroll_to` glides on a spring, and reduced motion snaps both. The scroll bar alpha is `bar_alpha()`. `list_view` paints row backgrounds, focus, selection, the bar and a skeleton state, and calls your closure once per visible row with its rect and column cells. Tokens live in `Theme::list`.

## Slider and stepper

`SliderSpec::new(min, max, step)` snaps and clamps values on a step grid, with the max always reachable and no f32 drift on steps like 0.5. `slider_layout(&theme.slider, area)` gives a track, a thumb and a label box at least 44 px tall, and the focus ring never reaches the label. `SliderState::apply(&Command, &layout)` takes core input commands (press and drag on the track, wheel, left and right, Home and End) and returns `Some(value)` when the value changed. `hold(Key)`, `release()` and `step(dt)` repeat a held key with the delay and interval from `InputConfig`, and the interval halves every `motion::time::CROSSFADE` seconds for two tiers. The thumb follows a spring and snaps under reduced motion. `StepperState` and `stepper_layout` do the same for minus and plus buttons with a value between, repeating while a button is held. Tokens live in `Theme::slider`.

## Segmented control

`Segment::new(label)` takes an optional `count` and `icon`. `measure_segments` reserves one count width from the widest count (at least three digits, `count_cap`), so changing a count never moves its neighbours. `layout_segments` places the cells for a `SegmentedConfig`: `SegmentWidth::Content` sizes cells by their label, `SegmentWidth::Equal` gives every cell the widest width. When the cells do not fit, `Overflow::Wrap` (the default) moves them to extra rows inside the width, and `Overflow::Scroll` keeps one row that scrolls sideways. The choice is a parameter. `SegmentedState` owns the selected index, the springs for selected and focus amounts and the scroll offset: `key` runs a `FocusGrid` row made with `segmented_row`, `pointer` takes `Press`, `Drag`, `Release` and `Scroll` commands (a press and drag highlight the segment under the pointer, release selects it), and `fit` keeps the selected and focused segments in view in scroll mode. `segmented_control` paints the track, a filled selected cell with a ring, and the shared pill focus on top, so selected and focused look different. Reduced motion snaps every spring. Tokens live in `Theme::segmented`.

## Tests

Run with lavapipe and one test thread:

```
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json \
env -u WAYLAND_DISPLAY -u DISPLAY cargo test --workspace --all-features -- --test-threads=1
```

The suites: focus, motion, input routing and text field in core, the aa, mips, cover, golden, tonemap and quality flag tests in render, theme and component layout tests in ui.

## Examples

`crates/glass_bench/examples/gallery.rs` renders every component in both themes to PNG headless (`cargo run -p glass_bench --example gallery -- out`), and with `--window` opens a winit window. `hello.rs` is a window with a rail of cards. Tests never open a window.

`crates/glass_bench/examples/bench.rs` is the benchmark: scripted widgets, scrolling lists, tabs, every quality level, images and a load ramp that finds the sustained load. See [benchmark.md](benchmark.md).

See [consuming.md](consuming.md) for using the crates from an app and [roadmap.md](roadmap.md) for what is missing.
