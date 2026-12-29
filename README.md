# glass_bench

A themeable wgpu UI toolkit for TV, tablet and kiosk apps: an instanced renderer (rounded rects, rings, glow, shadows, gradients, images with cover crop, text, frosted backdrop blur, shine), springs and tweens, a directional focus grid with column memory, pointer and key routing, and glass components. No egui, no network, no image decoding.

![Cinema theme](crates/glass_bench/docs/gallery-cinema.png)
![Daylight theme](crates/glass_bench/docs/gallery-daylight.png)

## Crates

| Crate | Holds |
|---|---|
| `glass_bench_core` (`crates/core/`) | geometry, motion, focus grid, input routing, text field, dp scale |
| `glass_bench_fonts` (`crates/fonts/`) | Inter and Noto subsets as bytes |
| `glass_bench_render` (`crates/render/`) | renderer, painter, text, quality ladder, tone mapping |
| `glass_bench_paint` (`crates/paint/`) | the command list (`Painter`, `TextStyle`, `Quality`), `no_std` with alloc |
| `glass_bench_soft` (`crates/soft/`) | `no_std` CPU renderer into a caller supplied pixel buffer |
| `glass_bench_ui` (`crates/ui/`) | `Theme` and the glass components |
| `glass_bench_check` (`crates/check/`) | test helpers: overlap, clipping, contrast, wrapping, tap targets, scene audit |
| `glass_bench_3d` (`crates/scene3d/`) | 3D renderer on wgpu, drawn into a texture view: PBR, environment light, camera, path tracer |
| `glass_bench_svg` (`crates/svg/`) | SVG icons through resvg, cached as textures, std only |
| `glass_bench` (`crates/glass_bench/`) | facade and examples |

## Checking screens in tests

`glass_bench_check` (facade feature `check`) needs no GPU. Contrast ratios are the WCAG 2.x success criteria 1.4.3 and 1.4.11 numbers; a gradient counts as its mean colour and blur as its tint.

| Helper | Does |
|---|---|
| `overlaps`, `overlapping_pairs` | rect intersection with a tolerance, every pair with area and labels |
| `outside` | how far a rect leaves its container |
| `contrast`, `contrast_ok` | WCAG ratio after compositing alpha over the background |
| `ContrastKind` | Normal 4.5, Large 3, NonText 3 |
| `effective_background` | composites the fills under a text |
| `tap_target_ok` | smaller side in dp against a minimum the caller passes (`MIN_TOUCH_DP` by default) |
| `wrap_report`, `words_split_mid_word` | lines, truncation, overflow, breaks inside a word |
| `audit(...).assert_clean()` | all of the above over a painted scene, with `allow(kind, label, reason)` |

## Android soft keyboards

A NativeActivity app gets composed text (emoji, CJK, swipe typing, autocorrect) when its APK includes `crates/glass_bench/android/org/glassbench/text/TextBridge.kt` and its `WindowApp` returns `Ui::text_input` from `text_input`.

## Firmware demo

`examples/uefi_demo` draws a dashboard (line graph, bar graph, buttons, text input, slider) straight into a UEFI graphics framebuffer with `glass_bench_soft`, no GPU and no OS. It is its own crate outside the workspace and needs nightly with `build-std`.

```
bash scripts/make-uefi-iso.sh              # out/glass-bench-uefi-demo.iso, prints the sha256
bash scripts/run-uefi-qemu.sh 1280 800     # headless QEMU with OVMF, screendump checks, exit 0 when all pass
BLT=1 bash scripts/run-uefi-qemu.sh 1280 800   # same through the GOP blt path
```

Copy the ISO to a Ventoy USB drive, boot it in UEFI mode and pick it from the Ventoy menu. Tab and the arrow keys move focus, Enter activates, typing fills the text input, Esc or the Quit button returns to the firmware. An optional `glass.conf` on the boot volume accepts `mode=WIDTHxHEIGHT`, `present=blt`, `strip=1` (colour test strip) and `quit_after=SECONDS`. The serial console prints the modes found, the one chosen with the rejected alternatives, and a heartbeat line every second.

## Try it

```
cargo run -p glass_bench --example gallery -- out
```

renders every component in both themes to PNG without a window. `cargo run --release -p glass_bench --example showcase_3d` opens a window with six 3D scenes and a switch for each effect of `glass_bench_3d` (`--help` lists the keys, `--stills DIR` and `--check` need no window). `cargo run -p glass_bench --example layout_rects -- chips 390 844 --json` prints the rects of a named flex or grid layout (`glass_bench::core::flow`) as text or JSON. See [docs/consuming.md](docs/consuming.md) to depend on it and [docs/glass-bench.md](docs/glass-bench.md) for the design.

## Agent skill

`skills/glass-bench/SKILL.md` tells an agent which part to reach for. Install it with `ln -s <checkout>/skills/glass-bench ~/.agents/skills/glass-bench`. `scripts/check-skill.sh` runs in CI and fails when it drifts from `docs/parts.md` or the code.

## Licence

MIT. Bundled fonts are SIL OFL 1.1.
