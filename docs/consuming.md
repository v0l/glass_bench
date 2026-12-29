# Consuming glasswork

## From an app workspace

Depend on the crates by git revision. Put the rev in one place in the workspace `Cargo.toml`:

```toml
[workspace.dependencies]
glasswork_core = { git = "https://github.com/v0l/glasswork", rev = "<commit>" }
glasswork_render = { git = "https://github.com/v0l/glasswork", rev = "<commit>" }
glasswork_ui = { git = "https://github.com/v0l/glasswork", rev = "<commit>" }
```

In a member crate:

```toml
glasswork_core = { workspace = true }
glasswork_ui = { workspace = true }
glasswork_render = { workspace = true, features = ["bundled-fonts", "kit"] }
```

`dolby_vision` implies `hdr`. An app that wants tone mapping without Dolby Vision enables `hdr` alone.

`Cargo.lock` records the resolved commit, and `rev` is bumped by hand to take a new version. The crates in the git dependency share one workspace, so cargo resolves the path dependencies between them inside the repository itself.

## Theme and icons from the app

The app owns its theme and its marks. A theme is Rust code over a base:

```rust
let mut theme = Theme::cinema().with_frame_override(Framed::Card, FrameStyleOverride {
    radius: Some(40.0),
    pad: Some(Insets::all(10.0)),
    ..FrameStyleOverride::NONE
});
theme.accent = Color::hex(0x2bb673);
theme.type_scale.title = 42.5;
set_default_theme(theme);
let mark = Icon::custom("brand", "M0 0H10V6H0Z", 10.0, 6.0)?;
icon(&mut painter, rect, mark, "", 700, tint);
```

## Local override while developing

Keep a checkout of this repository next to the app and point cargo at it without touching the manifests, in the app's `.cargo/config.toml`:

```toml
[patch."https://github.com/v0l/glasswork"]
glasswork_core = { path = "/home/user/git/glasswork/crates/core" }
glasswork_render = { path = "/home/user/git/glasswork/crates/render" }
glasswork_ui = { path = "/home/user/git/glasswork/crates/ui" }
glasswork_fonts = { path = "/home/user/git/glasswork/crates/fonts" }
```

Remove the file to go back to the pinned revision.
