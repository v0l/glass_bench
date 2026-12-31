use super::*;
use std::sync::{Mutex, OnceLock};

pub(crate) struct Device {
    adapter: wgpu::Adapter,
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
}

pub(crate) fn device() -> &'static Device {
    static DEVICE: OnceLock<Device> = OnceLock::new();
    DEVICE.get_or_init(|| {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("a GPU adapter, software Vulkan counts");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                required_features: glasswork_gpu::block_textures(&adapter),
                ..Default::default()
            }))
            .expect("a device");
        Device {
            adapter,
            device,
            queue,
        }
    })
}

pub(crate) fn gpu() -> (&'static wgpu::Device, &'static wgpu::Queue) {
    let d = device();
    (&d.device, &d.queue)
}

pub(crate) fn hairs(size: usize, colour: [u8; 3], peak: u8) -> Image {
    let mut rgba = vec![0u8; size * size * 4];
    let mut seed = 0x2545_F491u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    for _ in 0..size * size / 420 {
        let (mut x, mut y) = (next() * size as f32, next() * size as f32);
        let turn = 0.7 * (next() - 0.5);
        for _ in 0..28 {
            for (dx, weight) in [(0, 1.0), (1, 1.0), (2, 0.5), (3, 0.2)] {
                let at = ((y as usize % size) * size + (x as usize + dx) % size) * 4;
                let alpha = (peak as f32 * weight) as u8;
                if alpha > rgba[at + 3] {
                    rgba[at..at + 4].copy_from_slice(&[colour[0], colour[1], colour[2], alpha]);
                }
            }
            x = (x + turn).rem_euclid(size as f32);
            y = (y + 1.0).rem_euclid(size as f32);
        }
    }
    Image {
        width: size,
        height: size,
        rgba,
    }
}

pub(crate) fn renderer() -> Renderer3d {
    let d = device();
    Renderer3d::new(&d.adapter, &d.device, &d.queue)
}

pub(crate) fn live_target(size: u32) -> wgpu::TextureView {
    let shape = crate::pass::Shape::flat([size; 2], FORMAT);
    let target = crate::pass::attachment(&device().device, "live", shape);
    target.create_view(&Default::default())
}

#[derive(Debug)]
pub(crate) struct Frame {
    pub pixels: Vec<[u8; 4]>,
}

pub(crate) fn backend() -> wgpu::Backend {
    device().adapter.get_info().backend
}

pub(crate) trait Offscreen {
    fn render_gpu(&self, width: u32, height: u32) -> Option<Frame>;
}

impl<M: Material> Offscreen for Viewer<M> {
    fn render_gpu(&self, width: u32, height: u32) -> Option<Frame> {
        let image = renderer().render_rgba(self, width, height).ok()?;
        Some(Frame {
            pixels: image.as_chunks::<4>().0.to_vec(),
        })
    }
}

struct Greedy {
    on: bool,
}

impl Stage for Greedy {
    fn active(&self, _effects: &Effects) -> bool {
        self.on
    }

    fn render(&mut self, context: &mut StageContext) {
        let limits = context.device.limits();
        let _ = context.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("more than any GPU has"),
            size: wgpu::Extent3d {
                width: limits.max_texture_dimension_2d,
                height: limits.max_texture_dimension_2d,
                depth_or_array_layers: limits.max_texture_array_layers,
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

#[test]
fn running_out_of_gpu_memory_is_an_error_and_the_next_frame_draws() {
    let mut r = renderer();
    let greedy = Arc::new(Mutex::new(Greedy { on: false }));
    r.stages_mut().hdr.push(Box::new(greedy.clone()));
    let viewer = Viewer::new(triangle(), Camera::default());
    let before = r.render_rgba(&viewer, 64, 64).unwrap();
    greedy.lock().unwrap().on = true;
    let reported = (backend() != wgpu::Backend::Gl).then_some(OUT_OF_MEMORY);
    assert_eq!(r.render_rgba(&viewer, 64, 64).err(), reported);
    greedy.lock().unwrap().on = false;
    assert_eq!(r.render_rgba(&viewer, 64, 64).unwrap(), before);
}

fn triangle() -> Arc<Scene> {
    let surface: Surface = Surface {
        positions: vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        colour: [0.9, 0.3, 0.2],
        ..Default::default()
    };
    Arc::new(Scene {
        surfaces: vec![surface],
        radius: 1.5,
        ..Default::default()
    })
}

fn top() -> Camera {
    Camera {
        pitch: 1.5699,
        yaw: 0.0,
        ..Camera::default()
    }
}

fn pixel(image: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let at = ((y * width + x) * 4) as usize;
    [image[at], image[at + 1], image[at + 2]]
}

fn background() -> [u8; 3] {
    rgb(BACKGROUND).map(|v| (v * 255.0).round() as u8)
}

#[test]
fn a_surface_is_drawn_over_the_background_and_a_hidden_one_is_not() {
    let mut r = renderer();
    let lit = r
        .render_rgba(&Viewer::new(triangle(), top()), 64, 48)
        .unwrap();
    assert_eq!(lit.len(), 64 * 48 * 4);
    assert_ne!(pixel(&lit, 64, 32, 24), background());
    assert_eq!(pixel(&lit, 64, 0, 0), background());
    let hidden = r
        .render_rgba(
            &Viewer::new(triangle(), top()).looks(vec![Look::HIDDEN]),
            64,
            48,
        )
        .unwrap();
    assert_eq!(pixel(&hidden, 64, 32, 24), background());
}

#[test]
fn a_scene_is_uploaded_once_and_freed_when_nothing_holds_it() {
    let mut r = renderer();
    let kept = triangle();
    for _ in 0..3 {
        r.render_rgba(&Viewer::new(kept.clone(), top()), 16, 16)
            .unwrap();
    }
    assert_eq!((r.uploads(), r.resident_scenes()), (1, 1));
    r.render_rgba(&Viewer::new(triangle(), top()), 16, 16)
        .unwrap();
    assert_eq!((r.uploads(), r.resident_scenes()), (2, 2));
    r.render_rgba(&Viewer::new(kept.clone(), top()), 16, 16)
        .unwrap();
    assert_eq!(
        (r.uploads(), r.resident_scenes()),
        (2, 1),
        "the dropped scene is released"
    );
}

#[test]
fn the_target_size_can_change_between_frames() {
    let mut r = renderer();
    let viewer = Viewer::new(triangle(), top());
    for (w, h) in [(64, 48), (31, 77), (64, 48), (0, 0)] {
        let image = r.render_rgba(&viewer, w, h).unwrap();
        assert_eq!(image.len(), (w.max(1) * h.max(1) * 4) as usize);
    }
}

#[test]
fn a_live_trace_starts_again_when_the_environment_or_the_view_mode_changes() {
    let mut r = renderer();
    if !r.traces() {
        return;
    }
    let d = device();
    let target = d
        .device
        .create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 32,
                height: 32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: crate::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default());
    let trace = Trace {
        samples: 16,
        bounces: 2,
        per_frame: 16,
    };
    let plain = Viewer::new(triangle(), top()).trace(Some(trace));
    let studio = std::sync::Arc::new(crate::Environment::studio());
    let lit = plain
        .clone()
        .environment(Some(crate::EnvironmentLight::new(studio)));
    let short = lit.clone().trace(Some(Trace {
        samples: 4,
        bounces: 1,
        per_frame: 4,
    }));
    let heat = short.clone().mode(crate::RenderMode::Traversal);
    let mut stamps = Vec::new();
    for (name, viewer) in [
        ("plain", &plain),
        ("environment", &lit),
        ("length", &short),
        ("mode", &heat),
        ("mode back", &short),
    ] {
        for _ in 0..3 {
            r.render(viewer, &target, [32, 32]).unwrap();
        }
        stamps.push((name, r.trace_restarts()));
    }
    let restarts: Vec<u32> = stamps.iter().map(|(_, n)| *n).collect();
    assert_eq!(restarts, [1, 2, 3, 4, 5], "{stamps:?}");
}

#[test]
fn a_traced_frame_settles_on_devices_that_can_trace_and_is_refused_on_others() {
    let mut r = renderer();
    let viewer = Viewer::new(triangle(), top()).trace(Some(Trace {
        samples: 8,
        bounces: 2,
        per_frame: 4,
    }));
    match r.render_rgba(&viewer, 32, 32) {
        Ok(image) => {
            assert!(r.traces());
            assert_ne!(pixel(&image, 32, 16, 16), background());
        }
        Err(error) => assert!(!r.traces(), "{error}"),
    }
}
