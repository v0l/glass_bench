# glasswork_gpu

`GpuTimer` measures how long each wgpu render and compute pass takes, by label. `GpuTimer::when_supported` gives `None` on a device without timestamp queries. The 2D and 3D renderers of [glasswork](../glasswork/README.md) both use it.
