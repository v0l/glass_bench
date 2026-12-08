# glass_bench

A themeable wgpu UI toolkit for TV, tablet and kiosk apps: an instanced renderer (rounded rects, rings, glow, shadows, gradients, images with cover crop, text, frosted backdrop blur, shine), springs and tweens, a directional focus grid with column memory, pointer and key routing, and glass components. No egui, no network, no image decoding.

![Cinema theme](glass_bench/docs/gallery-cinema.png)
![Daylight theme](glass_bench/docs/gallery-daylight.png)

## Crates

| Crate | Holds |
|---|---|
| `glass_bench_core` (`core/`) | geometry, motion, focus grid, input routing, text field, dp scale |
| `glass_bench_fonts` (`fonts/`) | Inter and Noto subsets as bytes |
| `glass_bench_render` (`render/`) | renderer, painter, text, quality ladder, tone mapping |
| `glass_bench_ui` (`ui/`) | `Theme` and the glass components |
| `glass_bench` (`glass_bench/`) | facade and examples |

## Try it

```
cargo run -p glass_bench --example gallery -- out
```

renders every component in both themes to PNG without a window. See [docs/consuming.md](docs/consuming.md) to depend on it and [docs/glass-bench.md](docs/glass-bench.md) for the design.

## Licence

MIT. Bundled fonts are SIL OFL 1.1.
