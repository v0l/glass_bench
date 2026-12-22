# Consuming glass_bench

## From an app workspace

Depend on the crates by git revision. Put the rev in one place in the workspace `Cargo.toml`:

```toml
[workspace.dependencies]
glass_bench_core = { git = "https://github.com/v0l/glass_bench", rev = "<commit>" }
glass_bench_render = { git = "https://github.com/v0l/glass_bench", rev = "<commit>" }
glass_bench_ui = { git = "https://github.com/v0l/glass_bench", rev = "<commit>" }
```

In a member crate:

```toml
glass_bench_core = { workspace = true }
glass_bench_ui = { workspace = true, features = ["toml"] }
glass_bench_render = { workspace = true, features = ["bundled-fonts", "kit"] }
```

`dolby_vision` implies `hdr`. An app that wants tone mapping without Dolby Vision enables `hdr` alone.

`Cargo.lock` records the resolved commit, and `rev` is bumped by hand to take a new version. The crates in the git dependency share one workspace, so cargo resolves the path dependencies between them inside the repository itself.

## Theme and icons from the app

The app owns its theme and its marks. A theme is a TOML text loaded over a base:

```toml
[colors]
paper = "#dcebf5"
ink = "#1b1230"
accent = "#2bb673"

[tokens]
name = "scaled"

[tokens.type_scale]
title = 42.5

[panel.frame]
radius = 88.0

[card.frame]
radius = 40.0
pad = 10.0
```

```rust
let theme = Theme::from_toml(Theme::cinema(), include_str!("warm.toml"))?;
set_default_theme(theme);
let mark = Icon::custom("brand", "M0 0H10V6H0Z", 10.0, 6.0)?;
icon(&mut painter, rect, mark, "", 700, tint);
```

## Local override while developing

Keep a checkout of this repository next to the app and point cargo at it without touching the manifests, in the app's `.cargo/config.toml`:

```toml
[patch."https://github.com/v0l/glass_bench"]
glass_bench_core = { path = "/home/user/git/glass_bench/crates/core" }
glass_bench_render = { path = "/home/user/git/glass_bench/crates/render" }
glass_bench_ui = { path = "/home/user/git/glass_bench/crates/ui" }
glass_bench_fonts = { path = "/home/user/git/glass_bench/crates/fonts" }
```

Remove the file to go back to the pinned revision.
