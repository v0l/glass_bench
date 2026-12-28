use glass_bench::render::{SCENE_FORMAT, VideoLayer};
use glass_bench_3d::guarded;
use std::sync::Arc;

const LAYERS_IN_2D: u32 = 2;

pub struct Screen {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    size: [u32; 2],
    pub target: Option<wgpu::TextureView>,
}

struct Under {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
}

impl VideoLayer for Under {
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, _width: f32, _height: f32) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

const SHADER: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
struct Out { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}
@fragment fn fs(in: Out) -> @location(0) vec4<f32> {
    return textureSampleLevel(picture, smooth_sampler, in.uv, 0.0);
}";

impl Screen {
    pub fn new(device: &wgpu::Device) -> Screen {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("showcase"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("showcase"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                targets: &[Some(SCENE_FORMAT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Screen {
            pipeline,
            sampler,
            size: [0; 2],
            target: None,
        }
    }

    pub fn leaves_room(device: &wgpu::Device, window: [u32; 2]) -> bool {
        let spare = wgpu::TextureDescriptor {
            label: Some("room for the 2D layer"),
            size: wgpu::Extent3d {
                width: window[0],
                height: window[1],
                depth_or_array_layers: LAYERS_IN_2D,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SCENE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        guarded(device, || device.create_texture(&spare).destroy()).is_ok()
    }

    pub fn fits(&self, size: [u32; 2]) -> bool {
        self.size == size && self.target.is_some()
    }

    pub fn resize(
        &mut self,
        device: &wgpu::Device,
        size: [u32; 2],
    ) -> Arc<dyn VideoLayer + Send + Sync> {
        let target = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("showcase"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: glass_bench_3d::FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("showcase"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&target),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.size = size;
        self.target = Some(target);
        Arc::new(Under {
            pipeline: self.pipeline.clone(),
            group,
        })
    }
}
