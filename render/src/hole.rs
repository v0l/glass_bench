use glass_bench_core::geom::Rect;

const SHADER: &str = "
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(p[i], 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4(0.0, 0.0, 0.0, 0.0);
}
";

pub fn hole_scissor(rect: Rect, width: f32, height: f32) -> Option<(u32, u32, u32, u32)> {
    let x0 = rect.x.max(0.0).min(width);
    let y0 = rect.y.max(0.0).min(height);
    let x1 = rect.right().max(0.0).min(width);
    let y1 = rect.bottom().max(0.0).min(height);
    let (w, h) = (x1 - x0, y1 - y0);
    (w >= 1.0 && h >= 1.0).then_some((x0 as u32, y0 as u32, w as u32, h as u32))
}

pub(crate) struct HoleLayer {
    pipeline: wgpu::RenderPipeline,
}

impl HoleLayer {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> HoleLayer {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("holes"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("holes"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("holes"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        HoleLayer { pipeline }
    }

    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        holes: &[(u32, Rect)],
        width: f32,
        height: f32,
    ) {
        pass.set_pipeline(&self.pipeline);
        for (_, rect) in holes {
            let Some((x, y, w, h)) = hole_scissor(*rect, width, height) else {
                continue;
            };
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(0..3, 0..1);
        }
    }
}
