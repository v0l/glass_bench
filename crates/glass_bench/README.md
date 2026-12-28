# glass_bench

A themeable wgpu UI toolkit for TV and tablet apps: an instanced renderer (rounded rects, rings, glow, shadows, gradients, images with cover crop, text, frosted backdrop blur, shine), springs and tweens, a directional focus grid with column memory, pointer and key routing, and glass components. No egui, no network, no image decoding.

![Cinema theme](docs/gallery-cinema.png)
![Daylight theme](docs/gallery-daylight.png)

```rust
use glass_bench::{Gpu, Painter, Renderer, Skin, Theme};
use glass_bench::ui::button;

let mut r = Renderer::new(std::sync::Arc::new(Gpu::headless()?))?;
let skin = Skin::new(Theme::daylight());
let mut p = Painter::new(1280.0, 720.0);
button(&mut r, &mut p, &skin, "Play", 100.0, 100.0, 0.0, None, true, skin.theme.accent);
r.render(&p)?;
```

## Crates

`glass_bench_core` (geometry, motion, focus, input, text field, scale), `glass_bench_render`, `glass_bench_ui` (theme and components), `glass_bench_fonts` (Inter and Noto), and this facade.

## Features

`bundled-fonts` (Inter and Noto, about 6.5 MB, off by default), `dolby_vision`, `kit` (stills and layout helpers), `serde`, `layer-shell` and `session-lock` (Linux and FreeBSD).

## Examples

`winit_run` passes the window safe area in dp as `Ready::safe_dp` and `WindowApp::safe_area` (zero where the platform reports none); `cargo run --example safe_area` shows it. `cargo run --example gallery -- out` renders every component in both themes headless. `cargo run --example gallery -- --window` and `cargo run --example hello` open a window.

## Wayland session lock

`lock_run` locks the session through `ext-session-lock-v1` and runs a `WindowApp` on every output until one of them returns `Flow::Exit`. A crash or a failure leaves the session locked. The probe locks the current session for a second and unlocks it:

```
cargo run -p glass_bench --example lock_probe --features session-lock -- --json
```

## Wayland layer shell

`layer_run` puts a `WindowApp` on a wlr layer shell surface (bars, launchers, overlays). It needs the libwayland and libxkbcommon development packages and a compositor with `zwlr_layer_shell_v1`. It takes touch, composed text (`text-input-v3`) and the clipboard; an app copies and pastes through `WindowApp::copied`, `paste_requested` and `paste`, and places the input method popup with `WindowApp::ime_caret`.

```
cargo run -p glass_bench --example layer_demo --features bundled-fonts,layer-shell -- bar
cargo run -p glass_bench --example layer_probe --features layer-shell -- overlay --json
```

## Android

`FLAG= bash crates/glass_bench/packaging/android/build.sh` builds `target/android/glass_bench_hello.apk` (the `android_hello` example, x86_64, debug; drop `FLAG=` for release).
`emulator -avd <avd> -no-window -no-audio -gpu swiftshader_indirect` then `adb install -r target/android/glass_bench_hello.apk`.
`adb shell am start -n dev.glassbench.hello/android.app.NativeActivity`, then `adb logcat -s glassbench:I` shows `first frame presented` and `adb exec-out screencap -p > frame.png` reads it.

## Licence

MIT. Bundled fonts are SIL OFL 1.1.
