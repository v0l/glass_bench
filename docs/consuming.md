# Consuming glass_bench

## From the tvbench workspace

Today tvbench holds the crates under `glass/` and depends on them by path. After this repository is pushed, tvbench switches to a git dependency pinned to a revision and deletes `glass/`.

Workspace `Cargo.toml`, remove the five `glass/...` members:

```toml
members = ["crates/tv-core", "crates/tv-app", "crates/tv-providers", "crates/tv-remote", "tools/vkbd", "crates/tvbench-flash", "crates/tvbench-usb", "crates/tv-update"]
```

Add shared dependency entries so the rev lives in one place:

```toml
[workspace.dependencies]
glass_bench_core = { git = "https://github.com/v0l/glass_bench", rev = "<commit>" }
glass_bench_render = { git = "https://github.com/v0l/glass_bench", rev = "<commit>" }
glass_bench_ui = { git = "https://github.com/v0l/glass_bench", rev = "<commit>" }
```

`crates/tv-core/Cargo.toml`:

```toml
glass_bench_core = { workspace = true, features = ["serde"] }
```

`crates/tv-app/Cargo.toml`:

```toml
glass_bench_core = { workspace = true }
glass_bench_ui = { workspace = true }
glass_bench_render = { workspace = true, features = ["bundled-fonts", "dolby_vision", "kit"] }
```

`dolby_vision` implies `hdr`, so tvbench keeps `tonemap` and `dovi`. An app that wants tone mapping without Dolby Vision enables `hdr` alone.

Then:

```
git rm -r glass
cargo update -p glass_bench_core -p glass_bench_render -p glass_bench_ui
cargo test --workspace
```

and run `layoutshots` before and after, comparing the PNGs byte for byte. `Cargo.lock` records the resolved commit, and `rev` is bumped by hand to take a new version. The crates in the git dependency share one workspace, so cargo resolves `glass_bench_fonts` and the path dependencies between them inside the repository itself.

## Local override while developing

Keep a checkout of this repository next to the app and point cargo at it without touching the manifests, in the app's `.cargo/config.toml` (ignored by git in tvbench):

```toml
[patch."https://github.com/v0l/glass_bench"]
glass_bench_core = { path = "/home/user/git/glass_bench/crates/core" }
glass_bench_render = { path = "/home/user/git/glass_bench/crates/render" }
glass_bench_ui = { path = "/home/user/git/glass_bench/crates/ui" }
glass_bench_fonts = { path = "/home/user/git/glass_bench/crates/fonts" }
```

Remove the file to go back to the pinned revision. Edits in the checkout then show up in the app build straight away.

## Building screens

See [app-guide.md](app-guide.md) for the parts an app screen composes (scroll, Back, key maps, router, keyboard, settings list, dialogs) and [parts.md](parts.md) for the index.

## Testing a screen

```rust
let scale = Scale::fit(w, h, 1080.0, 1500.0);
let report = glass_bench::check::audit(&mut renderer, &painter, &Screen::new(&painter, scale));
report.assert_clean();
```

Enable the `check` feature of `glass_bench` in dev dependencies. The touch minimum defaults to `MIN_TOUCH_DP`; register targets with `Screen::target`.

## From any other app

```toml
glass_bench = { git = "https://github.com/v0l/glass_bench", rev = "<commit>", features = ["bundled-fonts"] }
```

or, once published to crates.io, `glass_bench = "0.1"`. Features are listed in [glass-bench.md](glass-bench.md).
