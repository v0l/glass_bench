use glasswork::render::{SCENE_FORMAT, TextureLayers, VideoLayer};
use glasswork_3d::guarded;
use std::sync::Arc;

const LAYERS_IN_2D: u32 = 2;

pub struct Screen {
    layers: TextureLayers,
    size: [u32; 2],
    pub target: Option<wgpu::TextureView>,
}

impl Screen {
    pub fn new(device: &wgpu::Device) -> Screen {
        Screen {
            layers: TextureLayers::new(device),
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
                format: glasswork_3d::FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let layer = self.layers.layer(device, &target);
        self.size = size;
        self.target = Some(target);
        Arc::new(layer)
    }
}
