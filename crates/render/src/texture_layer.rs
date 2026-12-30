use crate::{SCENE_FORMAT, VideoLayer};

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

pub struct TextureLayers {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

pub struct TextureLayer {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
}

impl VideoLayer for TextureLayer {
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, _width: f32, _height: f32) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl TextureLayers {
    pub fn new(device: &wgpu::Device) -> TextureLayers {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("texture layer"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("texture layer"),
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
        TextureLayers { pipeline, sampler }
    }

    pub fn layer(&self, device: &wgpu::Device, picture: &wgpu::TextureView) -> TextureLayer {
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("texture layer"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(picture),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        TextureLayer {
            pipeline: self.pipeline.clone(),
            group,
        }
    }
}
