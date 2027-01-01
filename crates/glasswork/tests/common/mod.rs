use glasswork::{Gpu, Renderer};
use glasswork_3d::{Effects, Stage, StageContext};
use std::sync::Arc;

pub fn renderer() -> Renderer {
    Renderer::new(Arc::new(
        Gpu::software().or_else(|_| Gpu::headless()).unwrap(),
    ))
    .unwrap()
}

pub struct FullAbove(pub u32);

impl Stage for FullAbove {
    fn active(&self, _effects: &Effects) -> bool {
        true
    }

    fn render(&mut self, context: &mut StageContext) {
        let limits = context.device.limits();
        let layers = match context.size()[0] > self.0 {
            true => limits.max_texture_array_layers,
            false => 1,
        };
        let side = match layers {
            1 => 1,
            _ => limits.max_texture_dimension_2d,
        };
        let _ = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a GPU that fills up"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
    }
}
