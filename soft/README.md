# glass_bench_soft

A `no_std` plus `alloc` CPU renderer for glass_bench. It runs the same `Painter` command list as the wgpu renderer into a pixel buffer the caller owns, with the pixel format and stride passed in (RGB, BGR or a bitmask, as a UEFI GOP reports them). Rounded rects, rings, gradients, shadows, images and text are anti aliased analytically. It follows the Low quality tier: no backdrop blur, no glow, shadows only when the chosen tier asks for them. `present` copies only the rectangle that changed since the last frame.

Part of [glass_bench](../glass_bench/README.md).
