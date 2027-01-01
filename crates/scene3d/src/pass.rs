use glasswork_core::geom::Rect;
use glasswork_gpu::GpuTimer;

pub const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub(super) const COMMON: &str = include_str!("common.wgsl");

pub(super) fn module(device: &wgpu::Device, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
    let source = parts.join("\n");
    #[cfg(test)]
    BUILT.with_borrow_mut(|built| built.push(source.clone()));
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    })
}

#[cfg(test)]
thread_local! {
    pub(super) static BUILT: std::cell::RefCell<Vec<String>> = Default::default();
}

pub(super) const ADD: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

pub(super) fn fullscreen(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    entries: (&str, &str),
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    fullscreen_with(device, None, (module, module), entries, format, blend)
}

pub(super) fn fullscreen_with(
    device: &wgpu::Device,
    layout: Option<&wgpu::PipelineLayout>,
    (vertex_module, fragment_module): (&wgpu::ShaderModule, &wgpu::ShaderModule),
    (vertex, fragment): (&str, &str),
    format: wgpu::TextureFormat,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout,
        vertex: wgpu::VertexState {
            module: vertex_module,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: fragment_module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: &[(u32, wgpu::BindingResource)],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = resources
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene3d pass"),
        layout,
        entries: &entries,
    })
}

#[derive(Clone, Copy)]
pub struct PassTiming<'a> {
    pub(super) timer: Option<&'a GpuTimer>,
    pub(super) label: &'static str,
}

impl<'a> PassTiming<'a> {
    pub const OFF: PassTiming<'static> = PassTiming {
        timer: None,
        label: "",
    };

    pub fn render(self) -> Option<wgpu::RenderPassTimestampWrites<'a>> {
        self.timer?.writes(self.label)
    }

    pub fn compute(self) -> Option<wgpu::ComputePassTimestampWrites<'a>> {
        self.timer?.compute_writes(self.label)
    }

    pub(super) fn edges(self) -> [Edge<'a>; 2] {
        let span = self.timer.and_then(|timer| timer.span(self.label));
        span.map_or([Edge(None), Edge(None)], |span| {
            span.map(|writes| Edge(Some(writes)))
        })
    }
}

pub(super) struct Edge<'a>(Option<wgpu::RenderPassTimestampWrites<'a>>);

impl Edge<'_> {
    pub fn mark(self, encoder: &mut wgpu::CommandEncoder, written: &wgpu::TextureView) {
        if self.0.is_some() {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene3d timing"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: written,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.0,
                ..Default::default()
            });
        }
    }
}

pub(super) fn run(
    timed: (&mut wgpu::CommandEncoder, PassTiming),
    pipeline: &wgpu::RenderPipeline,
    groups: &[&wgpu::BindGroup],
    target: &wgpu::TextureView,
    keep: bool,
) {
    run_layer(timed, pipeline, groups, target, (keep, 0), None);
}

pub(super) fn drawn_window(region: Option<Rect>, size: [u32; 2], each: u32) -> [u32; 4] {
    let Some(region) = region else {
        return [0, 0, size[0], size[1]];
    };
    let span = |from: f32, length: f32, most: u32| {
        let low = (from * each as f32).floor().clamp(0.0, most as f32);
        let high = ((from + length) * each as f32)
            .ceil()
            .clamp(low, most as f32);
        [low as u32, (high - low) as u32]
    };
    let [x, w] = span(region.x, region.w, size[0]);
    let [y, h] = span(region.y, region.h, size[1]);
    [x, y, w, h]
}

pub(super) fn run_layer(
    (encoder, timing): (&mut wgpu::CommandEncoder, PassTiming),
    pipeline: &wgpu::RenderPipeline,
    groups: &[&wgpu::BindGroup],
    target: &wgpu::TextureView,
    (keep, layer): (bool, u32),
    window: Option<[u32; 4]>,
) {
    let load = if keep {
        wgpu::LoadOp::Load
    } else if window.is_some() {
        wgpu::LoadOp::Clear(wgpu::Color::WHITE)
    } else {
        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
    };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("scene3d fullscreen"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: timing.render(),
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some([x, y, w, h]) = window {
        pass.set_scissor_rect(x, y, w, h);
    }
    pass.set_pipeline(pipeline);
    for (i, group) in groups.iter().enumerate() {
        pass.set_bind_group(i as u32, *group, &[]);
    }
    pass.draw(0..3, layer..layer + 1);
}

pub(super) struct Shape {
    pub size: [u32; 2],
    pub layers: u32,
    pub levels: u32,
    pub samples: u32,
    pub format: wgpu::TextureFormat,
}

impl Shape {
    pub(super) fn flat(size: [u32; 2], format: wgpu::TextureFormat) -> Shape {
        Shape {
            size,
            layers: 1,
            levels: 1,
            samples: 1,
            format,
        }
    }
}

pub(super) fn attachment(device: &wgpu::Device, label: &str, shape: Shape) -> wgpu::Texture {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    texture(device, label, shape, usage)
}

pub(super) fn texture(
    device: &wgpu::Device,
    label: &str,
    shape: Shape,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: shape.size[0].max(1),
            height: shape.size[1].max(1),
            depth_or_array_layers: shape.layers,
        },
        mip_level_count: shape.levels,
        sample_count: shape.samples,
        dimension: wgpu::TextureDimension::D2,
        format: shape.format,
        usage,
        view_formats: &[],
    })
}

pub(super) fn smooth_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("scene3d smooth"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

pub(super) fn uniform_buffer(device: &wgpu::Device, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scene3d uniform"),
        size: bytes,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
