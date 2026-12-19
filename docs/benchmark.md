# Benchmark example

`crates/glass_bench/examples/bench.rs` stresses the renderer, the widgets and the GPU with scripted input and writes the numbers to disk. It needs no app, no provider and no media server. The library half lives in `glass_bench::bench` (scenario stage, ramp, recorder, summary maths, system counter reader, report and HTML writers). The bench only runs when you ask for it.

## Run it

```
cargo run --release --example bench -- --scenario ramp --out DIR
cargo run --release --example bench -- --scenario fx --quality all --seconds 30 --headless --out DIR
cargo run --release --example bench -- report DIR/bench-ramp-1.json DIR2/bench-ramp-2.json
cargo run --release --example bench -- html DIR/bench-ramp-1.json
```

Flags: `--scenario widgets|scroll|tabs|fx|images|ramp|demo`, `--headless` (a real adapter or lavapipe without a window) or `--window` (the default, opens a window), `--size WxH`, `--hz N` (the refresh interval to hold, from the display mode in a window), `--quality auto|high|medium|low|all`, `--seconds N`, `--soak MINUTES` (ramp only), `--out DIR`.

`auto` leaves the governor on so you can watch it step down. A pinned level turns the governor off. `all` splits the run into three equal parts, High then Medium then Low, for a per level comparison. The ramp always pins High unless a level is given.

## Scenarios

| Scenario | What it draws and does |
|---|---|
| `widgets` | tab bar, buttons, pills, segmented control, slider, stepper, text in four sizes and three scripts, cards, skeleton row, blur ramp and a toast, with focus keys and value changes sent every 0.2 s |
| `scroll` | the virtualised list (1,100 rows for 8 s, then 100,000 rows for 8 s, repeating) and a horizontal rail of 400 card tiles. A 4 s script of wheel, fling, drag and release commands, then focus keys with the list following focus |
| `tabs` | five pages of 24 cards each, switched with select on the tab bar every few frames, with a crossfade and focus restored per page |
| `fx` | 48 shadowed, glowing, gradient cards with rings and radial lights, 14 frosted panels over a snapshot, and a blur ramp, at the pinned or cycled level |
| `images` | 96 live textures from 64 px to 4096 px (noise, gradients, digits drawn to a bitmap) as a cover crop grid and a scrolling wall, plus two new uploads per frame that replace the oldest of 24 |
| `demo` | six animated scenes in turn, each a sixth of `--seconds`: 2400 glowing particles, a three row poster carousel with shadows, glows, shine sweeps and titles, two layers of frosted panels over a moving carousel, a scrolling wall of text in six sizes and three scripts, 4000 line segments with clipped gradients, then all of them at once. The report gives average fps and 1% low per scene |
| `ramp` | quads, glyphs, blurred panels and live textures together, raised 30 percent per step (`Load::step`), 2 s per step |

All scripted input goes through core `Command` values and the real list, focus, segmented, slider and stepper state. The fake clock is the frame counter divided by the hz flag, so the same script gives the same digest every run. Timings come from the wall clock.

## Ramp rule

The stop rule is the refresh interval, 1000 / hz ms. A step ends after 2 s and at least 20 frames. The first step whose p95 frame time is above the interval ends the ramp. The report names the step before it as the sustained load and the step after as the first miss. With `--soak N` the sustained step is held for N minutes so drift in the frame time, temperature and clocks shows in the per second rows.

## Output

`bench-SCENARIO-TIME.json` holds the summary (overall, per quality level, ramp steps) and one row per second (fps, frame time distribution, quad and glyph counts, blur passes, upload bytes, texture bytes and count, quality, phase, step, CPU per core, temperature, clocks, GPU busy). `bench-SCENARIO-TIME.csv` has one row per frame: build, encode and present ms, total, quads, glyphs, draws, blur passes, quality, phase, step, upload bytes, texture bytes and count. Both are checkpointed every 10 s, and the JSON says `"complete": false` until the run ends, so a crash keeps the data.

Counters come from `/proc/stat`, `/sys/class/thermal`, cpufreq and `/sys/class/drm/*/device/gpu_busy_percent`. One that cannot be read is `null` and listed under `system.not_read`, never zero. Frame total is build plus encode plus the wait for the GPU, so a headless run measures the whole frame and a window measures through present.

`report FILE` prints the summary. `report A B` prints a side by side with the percent spread of B against A. `html FILE` writes one page with inline SVG charts (frame strip, load ramp, level comparison), no script and no network. It is laid out for 1280 and 390 pixel widths:

![Report page at 1280](../crates/glass_bench/docs/bench-report-1280.png)
![Report page at 390](../crates/glass_bench/docs/bench-report-390.png)

## Reference numbers: software Vulkan, not hardware

Measured with lavapipe (llvmpipe, LLVM 19.1.7, 256 bit) on a 24 core desktop CPU, headless, 60 Hz interval (16.67 ms), release build, scenario `ramp`, 2 s steps. The host was also running other jobs, so treat the last step or two as noisy. These are NOT GPU or Pi numbers. They show how the tool reads out and nothing else.

Sustained load is the last step whose p95 held the interval. The load is quads, glyphs, blurred panels and live textures.

| Size | Level | Sustained step | Quads | Glyphs | Panels | Textures | p95 ms | First miss step | p95 ms |
|---|---|---|---|---|---|---|---|---|---|
| 1920x1080 | High | 7 | 965 | 579 | 10 | 39 | 13.75 | 8 | 32.25 |
| 1920x1080 | Medium | 13 | 4660 | 2796 | 47 | 186 | 15.58 | 14 | 18.83 |
| 1920x1080 | Low | 10 | 2121 | 1273 | 21 | 85 | 14.79 | 11 | 17.49 |
| 3840x1080 | High | none | | | | | | 1 | 25.82 |
| 3840x1080 | Medium | none | | | | | | 1 | 18.11 |
| 3840x1080 | Low | 2 | 260 | 156 | 3 | 10 | 15.55 | 3 | 37.34 |

Scenario `fx`, 30 s split across the three levels, p95 frame ms and share of frames over the interval:

| Size | High | Medium | Low |
|---|---|---|---|
| 1920x1080 | 12.96 ms, 0.9% | 11.11 ms, 0.0% | 11.53 ms, 0.1% |
| 3840x1080 | 19.52 ms, 19.6% | 17.13 ms, 6.9% | 16.41 ms, 4.5% |

Commands:

```
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
__EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json \
env -u WAYLAND_DISPLAY -u DISPLAY \
cargo run --release --example bench -- --scenario ramp --headless --size 1920x1080 --quality high --out DIR
```

Repeat with `--size 3840x1080` and `--quality medium` and `low`. On a real GPU or a Pi leave the two Vulkan variables out and run `cargo run --release --example bench -- --scenario ramp --out DIR` for a window, or add `--headless` for no window and `--hz` to match the display. Medium beating High and Low on the 1080p ramp is within the run to run spread on a loaded host, run each level a few times and compare with `report A B`.
