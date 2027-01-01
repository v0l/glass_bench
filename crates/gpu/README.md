# glasswork_gpu

`GpuTimer` measures how long each wgpu render and compute pass takes, by label. Passes can overlap on a tiled GPU; the time they share is counted once, for the pass that ends first. `GpuTimer::when_supported` gives `None` on a device without timestamp queries. The 2D and 3D renderers of [glasswork](../glasswork/README.md) both use it.
