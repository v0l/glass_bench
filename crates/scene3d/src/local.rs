use crate::pass::{bind, uniform_buffer};

pub(super) const SHARED: &str = include_str!("local_light.wgsl");

pub(super) const ROWS: u32 = 8;

pub(super) const FRAME_BYTES: usize = 240;

fn size(count: usize) -> u64 {
    let _ = count;
    std::mem::size_of::<super::gpu::FrameUniform>() as u64 * 4
}

pub(super) struct Table {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Table {
    pub(super) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        count: usize,
    ) -> Table {
        let size = size(count);
        let buffer = uniform_buffer(device, size);
        let group = bind(device, layout, &[(0, buffer.as_entire_binding())]);
        Table { buffer, group }
    }

    pub(super) fn size(&self) -> u64 {
        self.buffer.size()
    }

    pub(super) fn write(&self, queue: &wgpu::Queue, rows: &[[[f32; 4]; ROWS as usize]]) {
        let bytes = bytemuck::cast_slice(rows);
        queue.write_buffer(&self.buffer, 0, bytes);
    }

    pub(super) fn grow(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        count: usize,
    ) {
        if self.size() >= packed_bytes(count) {
            return;
        }
        let size = size(count);
        let buffer = uniform_buffer(device, size);
        let group = bind(device, layout, &[(0, buffer.as_entire_binding())]);
        self.buffer = buffer;
        self.group = group;
    }

    pub(super) fn group(&self) -> wgpu::BindGroup {
        self.group.clone()
    }
}

pub(super) fn count(device: &wgpu::Device) -> usize {
    let limits = device.limits();
    let uniform = limits
        .max_uniform_buffer_binding_size
        .saturating_sub(FRAME_BYTES as u64);
    let per_light = ROWS as usize * std::mem::size_of::<[f32; 4]>();
    let by_uniform = (uniform as usize) / per_light;
    let by_stage = limits.max_storage_buffers_per_shader_stage as usize;
    by_uniform.min(by_stage.max(1))
}

pub(super) fn packed_bytes(count: usize) -> u64 {
    (count as u64 * ROWS as u64 * std::mem::size_of::<[f32; 4]>() as u64)
        .max(std::mem::size_of::<super::gpu::FrameUniform>() as u64)
}

pub(super) fn packed(
    lights: &[crate::PointLight],
    up: crate::Up,
) -> Vec<[[f32; 4]; ROWS as usize]> {
    let _ = up;
    lights
        .iter()
        .filter(|light| light.shines())
        .map(|light| {
            let (spot, axis, inner) = match light.spot {
                Some(spot) => (
                    1.0,
                    crate::norm(crate::sub(spot.target, light.position)),
                    spot.inner.cos(),
                ),
                None => (0.0, [0.0; 3], 1.0),
            };
            let radiance = light.radiance();
            let mut rows = [[0.0; 4]; ROWS as usize];
            rows[0] = [
                light.position[0],
                light.position[1],
                light.position[2],
                light.range.max(0.0),
            ];
            rows[1] = [radiance[0], radiance[1], radiance[2], light.power.max(0.0)];
            rows[2] = [axis[0], axis[1], axis[2], spot];
            rows[3] = [inner, 0.0, light.softness.clamp(0.0, 1.0), 0.0];
            rows
        })
        .collect()
}
