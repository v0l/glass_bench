# Roadmap

What a dense data app (about 1,100 entries, phone, tablet and TV) needs from glass_bench, checked against the code at the time of writing.

| Need | State | Where it stands |
|---|---|---|
| Dense virtualised list or table row | done | `crates/ui/src/list.rs`: `ListMetrics` visible range with overscan and hit test, `ScrollState` with wheel, touch, fling, glide, focus follow and a fading bar, `list_view` with a caller row painter, column layout and a skeleton state |
| Slider | done | `crates/ui/src/slider.rs`: `SliderSpec` step snapping, `SliderState` for drag, click, wheel, keys, Home and End, held key repeat and a spring thumb, `slider_layout` and `slider` |
| Stepper | done | `StepperState`, `stepper_layout` and `stepper`: minus and plus with long press repeat that speeds up in tiers |
| Segmented control | done | `crates/ui/src/segmented.rs`: equal or content widths, optional counts with reserved width and icons, wrap or scroll at narrow widths, selected look apart from focus, keyboard, pointer press, drag and release |
| Text input with IME on a phone | partial | `core::text_field::TextField` and `core::input::Ime` handle composition, selection and clipboard commands, and the tests in `crates/core/tests/input_routing.rs` cover them with fakes. There is no drawn input component (caret, selection, preedit underline), no winit ime wiring helper and no soft keyboard hint |
| Chart | missing | nothing in `ui` |
| Toast stack | partial | `toast` draws one toast. There is no queue, stacking, timeout or dismissal |

Each missing item has an issue in the tracker with its use case.

## Other open items

| Item | Notes |
|---|---|
| Quality flags | `blur`, `shadow` and `glow` are read by the renderer. `Renderer::profile_override` lets an app set them without a level |
| HDR | `hdr` is a cargo feature on `glass_bench_render`, off by default, see [glass-bench.md](glass-bench.md) |
| Publishing | `cargo publish --workspace --dry-run` passes with `publish = true` in a throwaway copy. The repo keeps `publish = false` until the owner decides |
