# glass_bench_svg

SVG icons for glass_bench. An SVG is parsed once with resvg (text and images off, no fonts, no file access), rasterised at the device pixel size it is drawn at, uploaded as a texture and drawn with `Painter::image`. The texture is reused every frame until the size changes.

```rust
let svg = SvgImage::parse(bytes, SvgColor::Mono)?;
let mut cache = SvgCache::new(budget_bytes);
painter.svg(&mut renderer, &mut cache, &svg, rect, SvgFit::Contain, theme_colour)?;
```

For icons drawn every frame keep an `SvgSlot` per icon: `cache.slot(&mut renderer, &svg, px_w, px_h)` once, then `painter.svg_slot(&mut slot, &mut renderer, &mut cache, rect, fit, tint)` each frame. A hit does no hash and no map lookup. A size change or an eviction marks the slot stale and the next call refreshes it.

`SvgColor::Mono` rasterises as white coverage so one texture serves every tint. `SvgColor::Own` keeps the colours of the file and draws with a white tint. The byte budget is the caller's; `Renderer::max_texture_side` and `texture_bytes` from `TextureUpload` say what the device allows.

## Library

resvg 0.51 (usvg parser, tiny-skia 0.12 rasteriser), default features off: no `text` (no fonts, no system font scan), no `raster-images` (no PNG, JPEG, GIF or WebP decoding), no `svgz`. It is the maintained, MIT or Apache 2.0 reference SVG renderer in Rust, so there is no home made parser or rasteriser here. `<text>` and `<image>` elements are refused with a reason, since drawing them without fonts or decoders would be silently wrong.

Cost of the dependency set: 56 crates in the tree against 12 for `glass_bench_paint` alone, 44 extra, built in about 10 s release with 3 jobs. `svg_cost` (resvg and the cache, nothing else) links to 2.1 MB. A binary that does not use the crate does not link it.

Limits are the caller's: `SvgLimits` (nesting depth, node count), the cache byte budget, and the uploader's `max_texture_side`.
