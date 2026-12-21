# Publishing

Status of the ten crates, checked with the dry run below. Nothing has been published.

## Order

`glass_bench_core`, `glass_bench_fonts`, `glass_bench_paint`, `glass_bench_render`, `glass_bench_soft`, `glass_bench_svg`, `glass_bench_ui`, `glass_bench_check`, `glass_bench_widgets`, `glass_bench`. `dupcheck` stays unpublished (`publish = false`, repo tooling). Every path dependency also carries `version = "0.1.0"`, so the published manifests resolve from the registry.

```
cargo publish --workspace --exclude dupcheck --dry-run --locked
```

This packages and builds each crate from its tarball in dependency order against a temporary registry, and ends with "aborting upload due to dry run" for all ten. A real publish is the same command without `--dry-run`, and needs the owner's registry token and go ahead.

## Checks

| check | result |
|---|---|
| facade re-exports the widget layer | `glass_bench::widgets` is `glass_bench_widgets`, next to `core`, `render` and `ui` |
| `publish = false` | removed from the workspace and every member |
| licence per crate | `LICENSE` in core, render, ui, widgets, glass_bench and the facade; fonts carries its own MIT and OFL texts |
| readme per crate | present in all six, referenced by `readme` in each manifest |
| docs | `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps` is clean, no broken intra doc links |
| doc comments | not added: AGENTS.md forbids code comments, so the examples live in `docs/widgets.md` and run as the `kiosk`, `phone` and `minimal` examples and their harness tests |
| MSRV | `rust-version = "1.90"`. The code uses let chains (stable since 1.88) and `cargo +1.90.0 check --workspace` passes. 1.85 was declared before and was wrong. 1.88 and 1.89 were not installed, so 1.90 is the lowest verified |

## Before a real publish

1. Run the gates in AGENTS.md.
2. Publish in the order above, waiting for each crate to appear in the index.
3. Tag the release.
