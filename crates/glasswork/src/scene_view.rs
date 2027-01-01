use glasswork_3d::{FORMAT, Material, OUT_OF_MEMORY, Painted, Renderer3d, Viewer, guarded};
use glasswork_render::{Renderer, SCENE_FORMAT, TextureLayer, TextureLayers};
use std::sync::Arc;

const DETAIL_STEP: f32 = 0.75;
const LEAST_DETAIL: f32 = 0.1;
const LAYERS_IN_2D: u32 = 2;

struct Shown {
    size: [u32; 2],
    target: wgpu::TextureView,
    layer: Arc<TextureLayer>,
}

pub struct SceneView {
    renderer: Renderer3d,
    layers: TextureLayers,
    shown: Option<Shown>,
    window: [u32; 2],
    detail: f32,
}

fn picture(
    device: &wgpu::Device,
    (label, format): (&str, wgpu::TextureFormat),
    size: [u32; 2],
    layers: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn leaves_room_for_2d(device: &wgpu::Device, window: [u32; 2]) -> bool {
    let kind = ("room for the 2D layer", SCENE_FORMAT);
    let usage = wgpu::TextureUsages::TEXTURE_BINDING;
    guarded(device, || {
        picture(device, kind, window, LAYERS_IN_2D, usage).destroy();
    })
    .is_ok()
}

fn area(size: [u32; 2]) -> u64 {
    u64::from(size[0]) * u64::from(size[1])
}

impl SceneView {
    pub fn new(r: &Renderer) -> SceneView {
        let gpu = &r.gpu;
        SceneView {
            renderer: Renderer3d::new(&gpu.adapter, &gpu.device, &gpu.queue),
            layers: TextureLayers::new(&gpu.device),
            shown: None,
            window: [1; 2],
            detail: 1.0,
        }
    }

    pub fn renderer(&self) -> &Renderer3d {
        &self.renderer
    }

    pub fn renderer_mut(&mut self) -> &mut Renderer3d {
        &mut self.renderer
    }

    pub fn detail(&self) -> f32 {
        self.detail
    }

    pub fn reset_detail(&mut self) {
        self.detail = 1.0;
    }

    pub fn release(&mut self, r: &mut Renderer) {
        r.set_video(None);
        self.shown = None;
        self.renderer.release();
    }

    pub fn draw<M: Material>(
        &mut self,
        r: &mut Renderer,
        viewer: &Viewer<M>,
        window: [u32; 2],
    ) -> Result<Painted, &'static str> {
        let window = window.map(|v| v.max(1));
        if area(window) < area(self.window) {
            self.reset_detail();
        }
        self.window = window;
        loop {
            let (drawn, roomy) = self.attempt(r, viewer);
            let short = !roomy || drawn == Err(OUT_OF_MEMORY);
            if !short || self.detail * DETAIL_STEP < LEAST_DETAIL {
                return drawn;
            }
            self.detail *= DETAIL_STEP;
            let [w, h] = self.window;
            let percent = self.detail * 100.0;
            log::warn!("GPU memory is short: 3D at {percent:.0}% of {w}x{h}");
        }
    }

    fn attempt<M: Material>(
        &mut self,
        r: &mut Renderer,
        viewer: &Viewer<M>,
    ) -> (Result<Painted, &'static str>, bool) {
        let size = self
            .window
            .map(|v| (v as f32 * self.detail).max(1.0) as u32);
        let resized = self.shown.as_ref().is_none_or(|s| s.size != size);
        let drawn = self.render(r, viewer, size);
        match drawn {
            Ok(_) => r.set_video(self.shown.as_ref().map(|s| s.layer.clone() as _)),
            Err(OUT_OF_MEMORY) => self.release(r),
            Err(_) => r.set_video(None),
        }
        let roomy = !resized || drawn.is_err() || leaves_room_for_2d(&r.gpu.device, self.window);
        (drawn, roomy)
    }

    fn render<M: Material>(
        &mut self,
        r: &mut Renderer,
        viewer: &Viewer<M>,
        size: [u32; 2],
    ) -> Result<Painted, &'static str> {
        if self.shown.as_ref().is_some_and(|s| s.size != size) {
            self.release(r);
        }
        let shown = match &mut self.shown {
            Some(shown) => shown,
            empty => empty.insert(shown(&r.gpu.device, &self.layers, size)?),
        };
        let scaled = (self.detail < 1.0).then(|| viewer.clone().scale_lines(self.detail));
        let viewer = scaled.as_ref().unwrap_or(viewer);
        self.renderer.render(viewer, &shown.target, size)
    }
}

fn shown(
    device: &wgpu::Device,
    layers: &TextureLayers,
    size: [u32; 2],
) -> Result<Shown, &'static str> {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    guarded(device, || {
        let target = picture(device, ("3D under the UI", FORMAT), size, 1, usage)
            .create_view(&Default::default());
        let layer = Arc::new(layers.layer(device, &target));
        Shown {
            size,
            target,
            layer,
        }
    })
}
