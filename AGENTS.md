# Working on glasswork

A UI concern lives once in `core` or `ui`, with a test. An app screen composes parts and never copies them.

## Before writing UI code

1. Read `docs/parts.md`. If a part covers the concern (scroll, Back, key maps, gestures, text focus, keyboard, settings rows, dialogs, toasts, empty states, lists), use it or extend it. Do not write a second one.
2. If no part covers it, add one to `core` (pure logic, no drawing) or `ui` (drawing on the painter), with tests, a gallery scene in `crates/glasswork/examples/common/parts.rs` or `gallery.rs`, and a row in `docs/parts.md`.
3. `scripts/check-parts.sh` runs in CI. It fails when a public module has no row, no test, or no gallery scene.
4. Agents load `skills/glasswork` first. `scripts/check-skill.sh` keeps it true.

## Rules

- No egui or other UI toolkit in the core crates.
- Nothing that names an app, a provider or a media item. Say "an app".
- No fonts bundled by default.
- No code comments. Names, tests and `docs/` carry the explanation.
- Pixel sizes come from the theme and `core::scale` (dp), never invented per screen. Touch targets are at least `MIN_TOUCH_DP`.
- A new component takes its radius, padding and gap from `theme.frame` (through a `Framed` entry), see `docs/theming.md`.
- Hover never scrolls and never moves focus under a stationary cursor. A tap activates with no hover first. Back always goes through `NavStack::back`.
- Public API changes are additive. A break bumps the version on purpose and says so.
- Check every GUI change at 1280x720, 1920x1080, 390x844 and 412x900 with the software renderer:

```
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json LIBGL_ALWAYS_SOFTWARE=1 cargo run -p glasswork --example gallery -- out
```

## Gates

Run `cargo hack check --workspace --each-feature --keep-going` before committing.

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features -- --test-threads=1
bash scripts/check-parts.sh
bash scripts/check-duplicates.sh
```

`scripts/check-duplicates.sh` blocks new clones and second definitions of a role, see `docs/dupcheck.md`. The baseline in `scripts/duplicates/` may only shrink.
