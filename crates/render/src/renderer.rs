use std::collections::HashMap;

use anyhow::{Context, Result};
use glyphon::{Cache, ColorMode, SwashCache, TextAtlas, TextRenderer, Viewport};
use wgpu::util::DeviceExt;

use glasswork_core::geom::Rect;

use crate::gpu_timer::{GpuTimer, PassTime};
use crate::hole::HoleLayer;
use crate::moving_text::MovingGlyphs;
use crate::text::TextEngine;
use glasswork_paint::{Instance, Item, Painter, Quality, QualityProfile, TextItem, TextureId};

pub const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub trait VideoLayer {
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, width: f32, height: f32);
    #[cfg(feature = "hdr")]
    fn draw_hdr(
        &self,
        _pass: &mut wgpu::RenderPass<'_>,
        _width: f32,
        _height: f32,
        _display_peak_nits: f32,
    ) -> bool {
        false
    }
    fn active(&self) -> bool {
        true
    }
}

impl glasswork_paint::TextMeasurer for Renderer {
    fn measure_text(
        &mut self,
        text: &str,
        style: &glasswork_paint::TextStyle,
    ) -> glasswork_paint::TextMetrics {
        Renderer::measure_text(self, text, style)
    }
}

static GPU_TIMESTAMPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn request_gpu_timestamps(on: bool) {
    GPU_TIMESTAMPS.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub type DeviceOpener =
    fn(&wgpu::Adapter, &wgpu::DeviceDescriptor<'_>) -> Result<(wgpu::Device, wgpu::Queue), String>;

static DEVICE_OPENER: std::sync::OnceLock<DeviceOpener> = std::sync::OnceLock::new();

pub fn set_device_opener(opener: DeviceOpener) {
    let _ = DEVICE_OPENER.set(opener);
}

fn lavapipe_icd_candidates() -> Vec<std::path::PathBuf> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Some(roots) = std::env::var_os("XDG_DATA_DIRS") {
        dirs.extend(std::env::split_paths(&roots).map(|r| r.join("vulkan/icd.d")));
    }
    dirs.push("/usr/local/share/vulkan/icd.d".into());
    dirs.push("/usr/share/vulkan/icd.d".into());
    dirs.push("/etc/vulkan/icd.d".into());
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut names: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        names.sort();
        found.extend(names.into_iter().filter(|p| {
            p.extension().is_some_and(|e| e == "json")
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().contains("lvp"))
        }));
    }
    found
}

#[allow(unsafe_code)]
fn pin_loader_to_cpu_icd() -> bool {
    static PINNED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PINNED.get_or_init(|| {
        let caller_set = std::env::var_os("VK_ICD_FILENAMES").is_some()
            || std::env::var_os("VK_DRIVER_FILES").is_some();
        let icd = lavapipe_icd_candidates().into_iter().next();
        if !caller_set && icd.is_none() {
            return false;
        }
        // SAFETY: runs once under OnceLock before this process creates a software instance;
        // the loader reads these variables only while creating an instance.
        unsafe {
            if let (false, Some(icd)) = (caller_set, icd) {
                std::env::set_var("VK_ICD_FILENAMES", icd);
            }
            if std::env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").is_none() {
                std::env::set_var("__EGL_VENDOR_LIBRARY_FILENAMES", "/nonexistent");
            }
        }
        true
    })
}

pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn instance_descriptor() -> wgpu::InstanceDescriptor {
        Self::instance_descriptor_for(cfg!(target_os = "android"))
    }

    pub fn instance_descriptor_for(android: bool) -> wgpu::InstanceDescriptor {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        if android {
            desc.flags.remove(wgpu::InstanceFlags::DEBUG);
        }
        desc
    }

    pub fn headless() -> Result<Gpu> {
        let instance = crate::timed("instance", || {
            wgpu::Instance::new(Self::instance_descriptor())
        });
        Self::with_instance(instance, None)
    }

    pub fn software() -> Result<Gpu> {
        static SOFTWARE: std::sync::OnceLock<Option<(wgpu::Instance, wgpu::Adapter)>> =
            std::sync::OnceLock::new();
        let pinned = pin_loader_to_cpu_icd();
        let (instance, adapter) = SOFTWARE
            .get_or_init(|| {
                let instance = wgpu::Instance::new(Gpu::instance_descriptor());
                let adapter =
                    pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
                        .into_iter()
                        .find(|a| a.get_info().device_type == wgpu::DeviceType::Cpu)?;
                Some((instance, adapter))
            })
            .clone()
            .with_context(|| {
                if pinned {
                    "no software adapter (install lavapipe or llvmpipe)"
                } else {
                    "no software adapter (no lavapipe ICD json found in the standard locations, so the loader was not pinned to the CPU ICD)"
                }
            })?;
        Self::with_adapter(adapter, instance)
    }

    #[cfg(feature = "noop")]
    pub fn noop() -> Result<Gpu> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::NOOP;
        desc.backend_options.noop = wgpu::NoopBackendOptions::enabled();
        Self::with_instance(wgpu::Instance::new(desc), None)
    }

    pub fn with_instance(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Gpu> {
        let adapter = crate::timed("adapter", || {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                force_fallback_adapter: false,
                compatible_surface: surface,
                apply_limit_buckets: false,
            }))
        })
        .context("no adapter")?;
        Self::with_adapter(adapter, instance)
    }

    fn with_adapter(adapter: wgpu::Adapter, instance: wgpu::Instance) -> Result<Gpu> {
        glasswork_gpu::check_adapter(&adapter)?;
        let offered = adapter.limits();
        let limits = wgpu::Limits {
            max_storage_buffers_per_shader_stage: offered.max_storage_buffers_per_shader_stage,
            max_storage_buffer_binding_size: offered.max_storage_buffer_binding_size,
            max_buffer_size: offered.max_buffer_size,
            ..wgpu::Limits::downlevel_defaults().using_resolution(offered)
        };
        let (device, queue) = crate::timed("device", || {
            let descriptor = wgpu::DeviceDescriptor {
                label: Some("glasswork"),
                required_limits: limits.clone(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                required_features: glasswork_gpu::block_textures(&adapter)
                    | if GPU_TIMESTAMPS.load(std::sync::atomic::Ordering::Relaxed) {
                        adapter.features() & wgpu::Features::TIMESTAMP_QUERY
                    } else {
                        wgpu::Features::empty()
                    },
                ..Default::default()
            };
            match DEVICE_OPENER.get() {
                Some(open) => open(&adapter, &descriptor).map_err(anyhow::Error::msg),
                None => Ok(pollster::block_on(adapter.request_device(&descriptor))?),
            }
        })
        .context("no device")?;
        Ok(Gpu {
            instance,
            adapter,
            device,
            queue,
        })
    }

    pub fn adapter_name(&self) -> String {
        self.adapter.get_info().name
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameStats {
    pub cpu_ms: f32,
    pub prepare_ms: f32,
    pub encode_ms: f32,
    pub submit_ms: f32,
    pub gpu_wait_ms: f32,
    pub kind_mpx: [f32; 7],
    pub kind_count: [u32; 7],
    pub opaque_quads: usize,
    pub hidden_quads: usize,
    pub lean_quads: usize,
    pub quads: usize,
    pub texts: usize,
    pub draws: usize,
    pub blur_passes: usize,
    pub passes: usize,
    pub pipeline_sets: usize,
    pub bind_group_sets: usize,
    pub bytes_uploaded: usize,
    pub buffers_created: usize,
    pub bind_groups_created: usize,
    pub textures_created: usize,
    pub quad_pixels: u64,
    pub overdraw: f32,
    pub target_bytes_written: u64,
    pub texture_bytes_sampled: u64,
}

#[derive(Default)]
struct Work {
    target_bytes: std::cell::Cell<u64>,
    sampled_bytes: std::cell::Cell<u64>,
    passes: std::cell::Cell<usize>,
    pipeline_sets: std::cell::Cell<usize>,
    bind_group_sets: std::cell::Cell<usize>,
    bytes_uploaded: std::cell::Cell<usize>,
    buffers_created: std::cell::Cell<usize>,
    bind_groups_created: std::cell::Cell<usize>,
    textures_created: std::cell::Cell<usize>,
}

fn bump(c: &std::cell::Cell<usize>, n: usize) {
    c.set(c.get() + n);
}

struct Tex {
    bind: wgpu::BindGroup,
    size: (u32, u32),
    bytes: usize,
    opaque: bool,
}

struct Target {
    view: wgpu::TextureView,
    texture: wgpu::Texture,
    size: (u32, u32),
}

struct MsaaTarget {
    view: wgpu::TextureView,
    size: (u32, u32),
    samples: u32,
}

struct Glass {
    full_half: wgpu::TextureView,
    quarter: wgpu::TextureView,
    eighth_a: wgpu::TextureView,
    eighth_b: wgpu::TextureView,
    result_bind: wgpu::BindGroup,
    sizes: [(u32, u32); 3],
    divisor: u32,
    full: (u32, u32),
}

enum Batch {
    Quads {
        tex: TextureId,
        kind: usize,
        range: std::ops::Range<u32>,
    },
    Text(Vec<TextItem>),
    Snapshot {
        region: Option<[f32; 4]>,
        key: u64,
    },
}

fn mix(h: u64, v: u64) -> u64 {
    (h ^ v).wrapping_mul(0x100000001b3).rotate_left(23)
}

fn hash_items(items: &[Item]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for it in items {
        match it {
            Item::Quad(inst, tex) => {
                h = mix(h, tex.0 as u64);
                for w in bytemuck::cast_slice::<Instance, u32>(std::slice::from_ref(inst)) {
                    h = mix(h, *w as u64);
                }
            }
            Item::Text(t) => {
                for b in t.text.as_bytes().chunks(8) {
                    let mut w = [0u8; 8];
                    w[..b.len()].copy_from_slice(b);
                    h = mix(h, u64::from_le_bytes(w));
                }
                for f in [
                    t.x,
                    t.y,
                    t.scale,
                    t.style.size,
                    t.style.line_height,
                    t.style.color.r,
                    t.style.color.g,
                    t.style.color.b,
                    t.style.color.a,
                    t.style.max_width.unwrap_or(-1.0),
                    t.clip.x,
                    t.clip.y,
                    t.clip.w,
                    t.clip.h,
                ] {
                    h = mix(h, f.to_bits() as u64);
                }
                h = mix(
                    h,
                    t.style.weight as u64
                        | (t.style.max_lines as u64) << 16
                        | (t.style.align as u64) << 40,
                );
            }
            Item::Snapshot => h = mix(h, 0x5a5a),
        }
    }
    h
}

pub struct Renderer {
    pub gpu: std::sync::Arc<Gpu>,
    pub text: TextEngine,
    pub quality: Quality,
    pub profile_override: Option<QualityProfile>,
    pub mipmaps: bool,
    pub msaa_override: Option<u32>,
    pub render_scale: f32,
    pub lean_pipelines: bool,
    pub direct_present: bool,
    translucent: bool,
    swash: SwashCache,
    atlas: TextAtlas,
    text_cache: Cache,
    moving_glyphs: MovingGlyphs,
    text_view: (u32, u32, u32),
    viewport: Viewport,
    text_renderers: Vec<TextRenderer>,
    ui_pipelines: HashMap<u32, UiPipelines>,
    ui_shader: wgpu::ShaderModule,
    ui_layout: wgpu::PipelineLayout,
    text_samples: u32,
    msaa_target: Option<MsaaTarget>,
    tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    globals_buf: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    instance_buf: wgpu::Buffer,
    instance_cap: usize,
    textures: HashMap<TextureId, Tex>,
    next_tex: u32,
    glass_key: Option<u64>,
    texture_generation: u64,
    target: Option<Target>,
    readback: Option<wgpu::Buffer>,
    readback_creations: u32,
    glass: Option<Glass>,
    blur_layout: wgpu::BindGroupLayout,
    blur_pipeline: wgpu::RenderPipeline,
    blit_pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
    blit_shader: wgpu::ShaderModule,
    blur_pipeline_layout: wgpu::PipelineLayout,
    pub stats: FrameStats,
    work: Work,
    pub pass_times: Vec<PassTime>,
    timer: Option<GpuTimer>,
    video: Option<std::sync::Arc<dyn VideoLayer + Send + Sync>>,
    holes: Vec<(u32, Rect)>,
    hole_layer: Option<HoleLayer>,
    hdr_peak: Option<f32>,
    #[cfg(feature = "hdr")]
    hdr_video: Option<Target>,
    #[cfg(feature = "hdr")]
    hdr_composer: Option<crate::tonemap::HdrComposer>,
}

const TEXT_BLEED: f32 = 0.5;

fn quad_pad(inst: &Instance) -> f32 {
    if inst.misc[2] == glasswork_paint::KIND_SHADOW && !inst.is_inset_shadow() {
        inst.misc[1] * glasswork_paint::SHADOW_REACH_SIGMAS + 2.0
    } else {
        1.5
    }
}

fn quad_bounds(inst: &Instance) -> Option<Rect> {
    let [x, y, w, h] = inst.rect;
    let [cx, cy, cw, ch] = inst.clip;
    Rect::new(x, y, w, h)
        .inflate(quad_pad(inst))
        .intersect(&Rect::new(cx, cy, cw, ch))
}

fn instance_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Float32x4,
        2 => Float32x4,
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x2,
        6 => Float32x4,
    ];
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Instance>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ATTRS,
    }
}

const PREMUL_OVER: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

const UI_PIPES: [(&str, &str, bool); 13] = [
    ("vs_main", "fs_fill", true),
    ("vs_main", "fs_shadow", true),
    ("vs_main", "fs_ring", true),
    ("vs_main", "fs_image", true),
    ("vs_main", "fs_shine", true),
    ("vs_main", "fs_radial", true),
    ("vs_main", "fs_line", true),
    ("vs_lean", "fs_lean_fill", true),
    ("vs_lean", "fs_lean_image", true),
    ("vs_flat", "fs_flat_fill", true),
    ("vs_flat", "fs_flat_image", true),
    ("vs_flat", "fs_flat_fill", false),
    ("vs_flat", "fs_flat_image", false),
];
const PAINT_KINDS: usize = 7;
const LEAN_FILL: usize = 7;
const LEAN_IMAGE: usize = 8;
const FLAT_FILL: usize = 9;
const FLAT_IMAGE: usize = 10;
const OPAQUE_FILL: usize = 11;
const OPAQUE_IMAGE: usize = 12;
const PIXEL_GRID_SLACK: f32 = 1.0e-3;

fn on_pixel_grid(v: f32, scale: f32) -> bool {
    let t = v * scale;
    (t - t.round()).abs() < PIXEL_GRID_SLACK
}

fn shown_rect(inst: &Instance, screen: Rect) -> Option<Rect> {
    let [x, y, w, h] = inst.rect;
    let [cx, cy, cw, ch] = inst.clip;
    Rect::new(x, y, w, h)
        .intersect(&Rect::new(cx, cy, cw, ch))
        .and_then(|r| r.intersect(&screen))
}

fn covers(outer: &Rect, inner: &Rect) -> bool {
    outer.x <= inner.x
        && outer.y <= inner.y
        && outer.right() >= inner.right()
        && outer.bottom() >= inner.bottom()
}

fn lean_pipeline(inst: &Instance, texture_opaque: bool, screen: Rect, scale: f32) -> Option<usize> {
    let kind = inst.misc[2];
    let (fill, image) = (
        kind == glasswork_paint::KIND_FILL,
        kind == glasswork_paint::KIND_IMAGE,
    );
    if !(fill || image) || inst.mid_stop().is_some() || inst.rect[2] <= 0.0 || inst.rect[3] <= 0.0 {
        return None;
    }
    let square = inst.misc[0] == 0.0;
    let solid = square && inst.c0[3] >= 1.0 && inst.c1[3] >= 1.0 && (fill || texture_opaque);
    let shown = shown_rect(inst, screen);
    let aligned = shown.is_some_and(|r| {
        [r.x, r.y, r.right(), r.bottom()]
            .into_iter()
            .all(|v| on_pixel_grid(v, scale))
    });
    Some(match (square && aligned, solid, fill) {
        (true, true, true) => OPAQUE_FILL,
        (true, true, false) => OPAQUE_IMAGE,
        (true, false, true) => FLAT_FILL,
        (true, false, false) => FLAT_IMAGE,
        (false, _, true) => LEAN_FILL,
        (false, _, false) => LEAN_IMAGE,
    })
}

type UiPipelines = [std::cell::OnceCell<wgpu::RenderPipeline>; UI_PIPES.len()];

fn make_ui_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    (vertex_entry, fragment_entry, blended): (&str, &str, bool),
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ui"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some(vertex_entry),
            compilation_options: Default::default(),
            buffers: &[Some(instance_layout())],
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragment_entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: SCENE_FORMAT,
                blend: blended.then_some(PREMUL_OVER),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState {
            count: samples,
            mask: !0,
            alpha_to_coverage_enabled: false,
        },
        multiview_mask: None,
        cache: None,
    })
}

impl Renderer {
    fn ui_pipeline(&self, samples: u32, kind: usize) -> &wgpu::RenderPipeline {
        self.ui_pipelines[&samples][kind].get_or_init(|| {
            make_ui_pipeline(
                &self.gpu.device,
                &self.ui_shader,
                &self.ui_layout,
                samples,
                UI_PIPES[kind],
            )
        })
    }

    pub fn profile(&self) -> QualityProfile {
        self.profile_override
            .unwrap_or_else(|| self.quality.profile())
    }

    #[cfg(feature = "bundled-fonts")]
    pub fn new(gpu: std::sync::Arc<Gpu>) -> Result<Renderer> {
        Self::with_fonts(gpu, &crate::text::FontSet::bundled())
    }

    pub fn with_fonts(gpu: std::sync::Arc<Gpu>, fonts: &crate::text::FontSet) -> Result<Renderer> {
        let text = crate::timed("fonts", || TextEngine::with_fonts(false, fonts));
        crate::timed("pipelines", || Self::build(gpu, text))
    }

    fn build(gpu: std::sync::Arc<Gpu>, text: TextEngine) -> Result<Renderer> {
        let device = &gpu.device;
        let queue = &gpu.queue;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ui"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/ui.wgsl").into()),
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tex"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&globals_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let mut ui_pipelines = HashMap::new();
        ui_pipelines.insert(1, UiPipelines::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: Quality::High.profile().anisotropy,
            ..Default::default()
        });
        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals_buf.as_entire_binding(),
            }],
        });
        let instance_cap = 4096;
        let instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (instance_cap * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blur"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/blur.wgsl").into()),
        });
        let blur_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blur"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let blur_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blur"),
            bind_group_layouts: &[Some(&blur_layout)],
            immediate_size: 0,
        });
        let make_blur = |format: wgpu::TextureFormat| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("blur"),
                layout: Some(&blur_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &blur_shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &blur_shader,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let blur_pipeline = make_blur(SCENE_FORMAT);
        let mut blit_pipelines = HashMap::new();
        blit_pipelines.insert(SCENE_FORMAT, make_blur(SCENE_FORMAT));

        let cache = Cache::new(device);
        let viewport = Viewport::new(device, &cache);
        let atlas = TextAtlas::with_color_mode(device, queue, &cache, SCENE_FORMAT, ColorMode::Web);

        let mut r = Renderer {
            gpu: gpu.clone(),
            text,
            quality: Quality::High,
            profile_override: None,
            mipmaps: true,
            msaa_override: None,
            render_scale: 1.0,
            lean_pipelines: true,
            direct_present: false,
            translucent: false,
            swash: SwashCache::new(),
            atlas,
            text_cache: cache,
            moving_glyphs: MovingGlyphs::default(),
            text_view: (0, 0, 0),
            viewport,
            text_renderers: Vec::new(),
            ui_pipelines,
            ui_shader: shader,
            ui_layout: layout,
            text_samples: 1,
            msaa_target: None,
            tex_layout,
            sampler,
            globals_buf,
            globals_bind,
            instance_buf,
            instance_cap,
            textures: HashMap::new(),
            next_tex: 1,
            glass_key: None,
            texture_generation: 0,
            target: None,
            readback: None,
            readback_creations: 0,
            glass: None,
            blur_layout,
            blur_pipeline,
            blit_pipelines,
            blit_shader: blur_shader,
            blur_pipeline_layout,
            stats: FrameStats::default(),
            work: Work::default(),
            pass_times: Vec::new(),
            timer: None,
            video: None,
            holes: Vec::new(),
            hole_layer: None,
            hdr_peak: None,
            #[cfg(feature = "hdr")]
            hdr_video: None,
            #[cfg(feature = "hdr")]
            hdr_composer: None,
        };
        let white = r.upload_with_id(TextureId::WHITE, 1, 1, &[255, 255, 255, 255]);
        let _ = white;
        Ok(r)
    }

    fn make_tex_bind(&self, view: &wgpu::TextureView) -> wgpu::BindGroup {
        self.gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tex"),
                layout: &self.tex_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
    }

    fn upload_with_id(&mut self, id: TextureId, w: u32, h: u32, rgba: &[u8]) -> TextureId {
        self.glass_key = None;
        self.texture_generation += 1;
        let mips = if self.makes_mips(w, h) {
            crate::mips::mip_count(w, h)
        } else {
            1
        };
        let chain;
        let data: &[u8] = if mips > 1 {
            chain = crate::mips::mip_chain(w, h, rgba);
            &chain
        } else {
            rgba
        };
        let texture = self.gpu.device.create_texture_with_data(
            &self.gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("image"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            data,
        );
        let view = texture.create_view(&Default::default());
        let bind = self.make_tex_bind(&view);
        self.textures.insert(
            id,
            Tex {
                bind,
                size: (w, h),
                bytes: data.len(),
                opaque: rgba.as_chunks::<4>().0.iter().all(|p| p[3] == u8::MAX),
            },
        );
        id
    }

    pub fn create_texture(&mut self, w: u32, h: u32, rgba: &[u8]) -> TextureId {
        let id = TextureId(self.next_tex);
        self.next_tex += 1;
        self.upload_with_id(id, w, h, rgba)
    }

    pub fn texture_size(&self, id: TextureId) -> Option<(u32, u32)> {
        self.textures.get(&id).map(|t| t.size)
    }

    pub fn remove_texture(&mut self, id: TextureId) {
        self.glass_key = None;
        self.texture_generation += 1;
        if id != TextureId::WHITE {
            self.textures.remove(&id);
        }
    }

    fn makes_mips(&self, w: u32, h: u32) -> bool {
        self.mipmaps && self.profile().mips && w > 1 && h > 1
    }

    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    pub fn texture_bytes(&self) -> usize {
        self.textures.values().map(|t| t.bytes).sum()
    }

    pub fn measured_text_boxes(
        &mut self,
        p: &glasswork_paint::Painter,
    ) -> Vec<(String, f32, f32, f32, f32)> {
        let mut out = Vec::new();
        for item in &p.items {
            let glasswork_paint::Item::Text(t) = item else {
                continue;
            };
            if !t.visible() {
                continue;
            }
            let m = self.text.measure(&t.text, &t.style);
            let r = t.measured_rect(&m);
            out.push((t.text.clone(), r.x, r.y, r.w, r.h));
        }
        out
    }

    pub fn truncated_texts(&mut self, p: &glasswork_paint::Painter) -> Vec<String> {
        let mut out = Vec::new();
        for item in &p.items {
            let glasswork_paint::Item::Text(t) = item else {
                continue;
            };
            if !t.inked() {
                continue;
            }
            if self.text.measure(&t.text, &t.style).truncated {
                out.push(t.text.clone());
            }
        }
        out
    }

    pub fn measure_text(
        &mut self,
        text: &str,
        style: &glasswork_paint::TextStyle,
    ) -> glasswork_paint::TextMetrics {
        self.text.measure(text, style)
    }

    pub fn text_lines(&mut self, text: &str, style: &glasswork_paint::TextStyle) -> Vec<String> {
        self.text.lines(text, style)
    }

    pub fn set_video(&mut self, layer: Option<std::sync::Arc<dyn VideoLayer + Send + Sync>>) {
        self.video = layer;
    }

    pub fn set_holes(&mut self, holes: &[(u32, Rect)]) {
        if self.holes != holes {
            self.holes.clear();
            self.holes.extend_from_slice(holes);
            self.glass_key = None;
        }
        if !self.holes.is_empty() && self.hole_layer.is_none() {
            self.hole_layer = Some(HoleLayer::new(&self.gpu.device, SCENE_FORMAT));
        }
    }

    pub fn holes(&self) -> &[(u32, Rect)] {
        &self.holes
    }

    pub fn set_translucent(&mut self, translucent: bool) {
        if self.translucent != translucent {
            self.translucent = translucent;
            self.glass_key = None;
        }
    }

    pub fn translucent(&self) -> bool {
        self.translucent
    }

    fn layered(&self) -> bool {
        self.video_active() || !self.holes.is_empty()
    }

    fn video_active(&self) -> bool {
        self.video.as_ref().is_some_and(|v| v.active())
    }

    pub fn text_settling(&self) -> bool {
        self.text.settling()
    }

    fn begin_text(&mut self, w: u32, h: u32, scale: f32) {
        let view = (w, h, scale.to_bits());
        if self.text_view != view {
            self.text_view = view;
            self.text.forget_motion();
        }
        let frame_bytes = w as usize * h as usize * 4;
        if self.moving_glyphs.is_over(frame_bytes) {
            self.moving_glyphs = MovingGlyphs::default();
            self.text_renderers.clear();
            self.atlas = TextAtlas::with_color_mode(
                &self.gpu.device,
                &self.gpu.queue,
                &self.text_cache,
                SCENE_FORMAT,
                ColorMode::Web,
            );
        }
        self.text.begin_frame();
    }

    pub fn frame_key(&self, painter: &Painter) -> Option<u64> {
        if self.video_active() || self.text_settling() {
            return None;
        }
        let p = self.profile();
        let mut h = hash_items(&painter.items);
        for v in [
            painter.width.to_bits() as u64,
            painter.height.to_bits() as u64,
            self.render_scale.to_bits() as u64,
            self.translucent as u64,
            self.texture_generation,
            self.hdr_peak
                .map(|n| n.to_bits() as u64)
                .unwrap_or(u64::MAX),
            p.blur as u64
                | (p.shadow as u64) << 1
                | (p.glow as u64) << 2
                | (p.mips as u64) << 3
                | (p.ambient_motion as u64) << 4,
            p.blur_divisor as u64 | (p.blur_passes as u64) << 16 | (p.msaa_samples as u64) << 32,
            self.msaa_override.map(|m| m as u64).unwrap_or(u64::MAX),
        ] {
            h = mix(h, v);
        }
        for (id, r) in &self.holes {
            h = mix(h, *id as u64);
            for f in [r.x, r.y, r.w, r.h] {
                h = mix(h, f.to_bits() as u64);
            }
        }
        Some(h)
    }

    pub fn set_hdr_output(&mut self, display_peak_nits: Option<f32>) {
        self.hdr_peak = display_peak_nits;
    }

    pub fn hdr_output(&self) -> Option<f32> {
        self.hdr_peak
    }

    #[cfg(feature = "hdr")]
    fn ensure_hdr_video(&mut self, w: u32, h: u32) {
        if self.hdr_video.as_ref().is_some_and(|t| t.size == (w, h)) {
            return;
        }
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hdr_video"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: crate::tonemap::HDR_VIDEO_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.hdr_video = Some(Target {
            view,
            texture,
            size: (w, h),
        });
    }

    fn ensure_target(&mut self, w: u32, h: u32) {
        if self.target.as_ref().is_some_and(|t| t.size == (w, h)) {
            return;
        }
        bump(&self.work.textures_created, 1);
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SCENE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.target = Some(Target {
            view,
            texture,
            size: (w, h),
        });
        self.glass = None;
        self.glass_key = None;
    }

    fn ensure_msaa(&mut self, w: u32, h: u32, samples: u32) {
        if samples > 1 {
            self.ui_pipelines.entry(samples).or_default();
        }
        if samples != self.text_samples {
            self.text_renderers.clear();
            self.text_samples = samples;
        }
        if samples <= 1 {
            self.msaa_target = None;
            return;
        }
        if self
            .msaa_target
            .as_ref()
            .is_some_and(|m| m.size == (w, h) && m.samples == samples)
        {
            return;
        }
        bump(&self.work.textures_created, 1);
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene msaa"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format: SCENE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        self.msaa_target = Some(MsaaTarget {
            view: texture.create_view(&Default::default()),
            size: (w, h),
            samples,
        });
    }

    fn make_rt(&self, w: u32, h: u32) -> (wgpu::Texture, wgpu::TextureView) {
        bump(&self.work.textures_created, 1);
        let t = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glass"),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SCENE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let v = t.create_view(&Default::default());
        (t, v)
    }

    fn ensure_glass(&mut self, full: (u32, u32)) {
        let div = self.profile().blur_divisor;
        if self
            .glass
            .as_ref()
            .is_some_and(|g| g.divisor == div && g.full == full)
        {
            return;
        }
        let half = ((full.0 / 2).max(1), (full.1 / 2).max(1));
        let quarter = ((full.0 / 4).max(1), (full.1 / 4).max(1));
        let eighth = ((full.0 / div).max(1), (full.1 / div).max(1));
        let (_, full_half) = self.make_rt(half.0, half.1);
        let (_, q) = self.make_rt(quarter.0, quarter.1);
        let (_, a) = self.make_rt(eighth.0, eighth.1);
        let (_, b) = self.make_rt(eighth.0, eighth.1);
        let result_bind = self.make_tex_bind(&b);
        self.glass = Some(Glass {
            full_half,
            quarter: q,
            eighth_a: a,
            eighth_b: b,
            result_bind,
            sizes: [half, quarter, eighth],
            divisor: div,
            full,
        });
        self.glass_key = None;
    }

    #[allow(clippy::too_many_arguments)]
    fn blur_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        src: &wgpu::TextureView,
        dst: &wgpu::TextureView,
        region: Option<[f32; 4]>,
        params: [f32; 4],
        label: &'static str,
    ) {
        bump(&self.work.buffers_created, 1);
        bump(&self.work.bind_groups_created, 1);
        bump(&self.work.passes, 1);
        bump(&self.work.pipeline_sets, 1);
        bump(&self.work.bind_group_sets, 1);
        bump(&self.work.bytes_uploaded, 16);
        let (dw, dh) = (dst.texture().width(), dst.texture().height());
        let scissor = region.map(|r| {
            let x0 = ((r[0].clamp(0.0, 1.0) * dw as f32).floor() as u32).min(dw.saturating_sub(1));
            let y0 = ((r[1].clamp(0.0, 1.0) * dh as f32).floor() as u32).min(dh.saturating_sub(1));
            let x1 = ((r[2].clamp(0.0, 1.0) * dw as f32).ceil() as u32).clamp(x0 + 1, dw);
            let y1 = ((r[3].clamp(0.0, 1.0) * dh as f32).ceil() as u32).clamp(y0 + 1, dh);
            (x0, y0, x1 - x0, y1 - y0)
        });
        let dst_px = scissor.map_or(dw as u64 * dh as u64, |s| s.2 as u64 * s.3 as u64);
        let taps = match params[2] as u32 {
            0 => 4,
            1 => 5,
            _ => 1,
        };
        self.work
            .target_bytes
            .set(self.work.target_bytes.get() + dst_px * 4);
        self.work
            .sampled_bytes
            .set(self.work.sampled_bytes.get() + dst_px * 4 * taps);
        let buf = self
            .gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("blur params"),
                contents: bytemuck::cast_slice(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let bind = self
            .gpu
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("blur"),
                layout: &self.blur_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(src),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("blur"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if scissor.is_some() {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: self.timer.as_ref().and_then(|t| t.writes(label)),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some((x, y, w, h)) = scissor {
            pass.set_scissor_rect(x, y, w, h);
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }

    fn run_blur(&mut self, encoder: &mut wgpu::CommandEncoder, region: Option<[f32; 4]>, key: u64) {
        let (w, h) = self.target.as_ref().unwrap().size;
        self.ensure_glass((w, h));
        let passes = self.profile().blur_passes;
        let flags = self.profile().shadow as u64 | (self.profile().glow as u64) << 1;
        let key = mix(
            mix(
                mix(key, passes as u64),
                self.glass.as_ref().unwrap().divisor as u64,
            ),
            flags,
        );
        if !self.layered() && self.glass_key == Some(key) {
            return;
        }
        self.glass_key = Some(key);
        let pipe = &self.blur_pipeline;
        let g = self.glass.as_ref().unwrap();
        let scene = &self.target.as_ref().unwrap().view;
        let [half, quarter, eighth] = g.sizes;
        let margin_x = 12.0 * g.divisor as f32 / w as f32;
        let margin_y = 12.0 * g.divisor as f32 / h as f32;
        let region = region.map(|r| {
            [
                r[0] - margin_x,
                r[1] - margin_y,
                r[2] + margin_x,
                r[3] + margin_y,
            ]
        });
        let px = |s: (u32, u32), k: f32| [k / s.0 as f32, k / s.1 as f32, 0.0, 0.0];
        let this: &Renderer = self;
        this.blur_pass(
            encoder,
            pipe,
            scene,
            &g.full_half,
            region,
            px((w, h), 1.0),
            "blur_down_half",
        );
        this.blur_pass(
            encoder,
            pipe,
            &g.full_half,
            &g.quarter,
            region,
            px(half, 1.0),
            "blur_down_quarter",
        );
        this.blur_pass(
            encoder,
            pipe,
            &g.quarter,
            &g.eighth_a,
            region,
            px(quarter, 1.0),
            "blur_down_small",
        );
        for _ in 0..passes {
            let mut hp = px(eighth, 1.0);
            hp[1] = 0.0;
            hp[2] = 1.0;
            this.blur_pass(
                encoder,
                pipe,
                &g.eighth_a,
                &g.eighth_b,
                region,
                hp,
                "blur_h",
            );
            let mut vp = px(eighth, 1.0);
            vp[0] = 0.0;
            vp[2] = 1.0;
            this.blur_pass(
                encoder,
                pipe,
                &g.eighth_b,
                &g.eighth_a,
                region,
                vp,
                "blur_v",
            );
        }
        this.blur_pass(
            encoder,
            pipe,
            &g.eighth_a,
            &g.eighth_b,
            region,
            [0.0, 0.0, if this.translucent { 3.0 } else { 2.0 }, 0.0],
            "blur_final",
        );
        self.stats.blur_passes += 3 + passes as usize * 2 + 1;
    }

    fn build_batches(&mut self, painter: &Painter, instances: &mut Vec<Instance>) -> Vec<Batch> {
        let items = &painter.items;
        let screen = Rect::new(0.0, 0.0, painter.width, painter.height);
        let scale = self.effective_scale();
        let lean = self.lean_pipelines;
        let mut batches: Vec<Batch> = Vec::new();
        let mut open_text: Vec<Rect> = Vec::new();
        let profile = self.profile();
        let mut hidden = vec![false; items.len()];
        let mut cover: Option<Rect> = None;
        for (i, it) in items.iter().enumerate().rev() {
            match it {
                Item::Snapshot if profile.blur => cover = None,
                Item::Quad(inst, tex) if lean => {
                    let shown = shown_rect(inst, screen);
                    let padded = quad_bounds(inst).and_then(|r| r.intersect(&screen));
                    hidden[i] = match (&cover, padded) {
                        (Some(c), Some(p)) => covers(c, &p),
                        (_, None) => true,
                        _ => false,
                    };
                    let texture_opaque = self.textures.get(tex).is_some_and(|t| t.opaque);
                    let opaque = matches!(
                        lean_pipeline(inst, texture_opaque, screen, scale),
                        Some(OPAQUE_FILL | OPAQUE_IMAGE)
                    );
                    if let (true, false, Some(s)) = (opaque, hidden[i], shown)
                        && cover.is_none_or(|c| s.w * s.h > c.w * c.h)
                    {
                        cover = Some(s);
                    }
                }
                _ => {}
            }
        }
        let mut sampled = false;
        for (idx, it) in items.iter().enumerate() {
            sampled |= profile.blur && matches!(it, Item::Snapshot);
            match it {
                Item::Quad(inst, tex) => {
                    if !inst.drawn_by(&profile) || (*tex == TextureId::GLASS && !sampled) {
                        continue;
                    }
                    if hidden[idx] {
                        self.stats.hidden_quads += 1;
                        continue;
                    }
                    let idx = instances.len() as u32;
                    instances.push(*inst);
                    let texture_opaque = self.textures.get(tex).is_some_and(|t| t.opaque);
                    let kind = lean
                        .then(|| lean_pipeline(inst, texture_opaque, screen, scale))
                        .flatten()
                        .unwrap_or((inst.misc[2] as usize).min(PAINT_KINDS - 1));
                    match kind {
                        OPAQUE_FILL | OPAQUE_IMAGE => self.stats.opaque_quads += 1,
                        LEAN_FILL | LEAN_IMAGE | FLAT_FILL | FLAT_IMAGE => {
                            self.stats.lean_quads += 1
                        }
                        _ => {}
                    }
                    let clear_of_text = quad_bounds(inst)
                        .is_none_or(|q| !open_text.iter().any(|t| t.intersects(&q)));
                    let text = if clear_of_text && matches!(batches.last(), Some(Batch::Text(_))) {
                        batches.pop()
                    } else {
                        open_text.clear();
                        None
                    };
                    match batches.last_mut() {
                        Some(Batch::Quads {
                            tex: t,
                            kind: k,
                            range,
                        }) if *t == *tex && *k == kind => range.end = idx + 1,
                        _ => batches.push(Batch::Quads {
                            tex: *tex,
                            kind,
                            range: idx..idx + 1,
                        }),
                    }
                    batches.extend(text);
                }
                Item::Text(t) => {
                    let m = self.text.measure(&t.text, &t.style);
                    let bleed = t.style.size * t.scale * TEXT_BLEED;
                    if let Some(b) = t.measured_rect(&m).inflate(bleed).intersect(&t.clip) {
                        open_text.push(b);
                    }
                    match batches.last_mut() {
                        Some(Batch::Text(v)) => v.push(t.clone()),
                        _ => batches.push(Batch::Text(vec![t.clone()])),
                    }
                }
                Item::Snapshot => {
                    if profile.blur {
                        open_text.clear();
                        let key = hash_items(&items[..idx]);
                        batches.push(Batch::Snapshot { region: None, key });
                    }
                }
            }
        }
        let mut region: Option<[f32; 4]> = None;
        for i in (0..batches.len()).rev() {
            match &batches[i] {
                Batch::Quads { tex, range, .. } if *tex == TextureId::GLASS => {
                    for inst in &instances[range.start as usize..range.end as usize] {
                        let u = inst.uv;
                        region = Some(match region {
                            Some(r) => [
                                r[0].min(u[0]),
                                r[1].min(u[1]),
                                r[2].max(u[2]),
                                r[3].max(u[3]),
                            ],
                            None => u,
                        });
                    }
                }
                Batch::Snapshot { key, .. } => match region.take() {
                    Some(r) => {
                        let mut k = *key;
                        for v in r {
                            k = mix(k, v.to_bits() as u64);
                        }
                        batches[i] = Batch::Snapshot {
                            region: Some(r),
                            key: k,
                        };
                    }
                    None => {
                        batches.remove(i);
                    }
                },
                _ => {}
            }
        }
        batches
    }

    pub fn render(&mut self, painter: &Painter) -> Result<()> {
        self.render_to(painter, None)
    }

    pub fn target_size(&self, width: f32, height: f32) -> (u32, u32) {
        let w = width.round().max(1.0) as u32;
        let h = height.round().max(1.0) as u32;
        let scale = self.effective_scale();
        if scale >= 1.0 {
            (w, h)
        } else {
            (
                ((w as f32 * scale).round() as u32).max(1),
                ((h as f32 * scale).round() as u32).max(1),
            )
        }
    }

    fn effective_scale(&self) -> f32 {
        if self.layered() {
            1.0
        } else {
            self.render_scale.clamp(0.25, 1.0)
        }
    }

    pub fn render_to(
        &mut self,
        painter: &Painter,
        present: Option<(&wgpu::TextureView, wgpu::TextureFormat)>,
    ) -> Result<()> {
        let started = std::time::Instant::now();
        let w = painter.width.round().max(1.0) as u32;
        let h = painter.height.round().max(1.0) as u32;
        let scale = self.effective_scale();
        let (tw, th) = self.target_size(painter.width, painter.height);
        self.ensure_target(tw, th);
        let samples = if self.layered() {
            1
        } else {
            self.msaa_override.unwrap_or(self.profile().msaa_samples)
        };
        let samples = if samples > 1
            && !self
                .gpu
                .adapter
                .get_texture_format_features(SCENE_FORMAT)
                .flags
                .sample_count_supported(samples)
        {
            1
        } else {
            samples
        };
        self.ensure_msaa(tw, th, samples);
        self.begin_text(tw, th, scale);
        self.stats = FrameStats::default();
        let carried_textures = self.work.textures_created.take();
        self.work = Work::default();
        self.work.textures_created.set(carried_textures);
        bump(&self.work.bytes_uploaded, 16);
        if let Some(t) = &self.timer {
            t.begin_frame();
        }
        let queue = self.gpu.queue.clone();
        let device = self.gpu.device.clone();
        queue.write_buffer(
            &self.globals_buf,
            0,
            bytemuck::cast_slice(&[w as f32, h as f32, scale, 0.0f32]),
        );
        self.viewport.update(
            &queue,
            glyphon::Resolution {
                width: tw,
                height: th,
            },
        );

        let mut instances: Vec<Instance> = Vec::with_capacity(painter.items.len());
        let mut batches = self.build_batches(painter, &mut instances);
        self.stats.quads = instances.len();
        for inst in &instances {
            let k = (inst.misc[2] as usize).min(6);
            let pad = quad_pad(inst);
            let (tw_f, th_f) = (w as f32, h as f32);
            let x0 = (inst.rect[0] - pad).max(0.0);
            let y0 = (inst.rect[1] - pad).max(0.0);
            let x1 = (inst.rect[0] + inst.rect[2] + pad).min(tw_f);
            let y1 = (inst.rect[1] + inst.rect[3] + pad).min(th_f);
            self.stats.kind_mpx[k] += (x1 - x0).max(0.0) * (y1 - y0).max(0.0) / 1.0e6;
            self.stats.kind_count[k] += 1;
        }
        let quad_px: f64 = self.stats.kind_mpx.iter().map(|m| *m as f64 * 1.0e6).sum();
        self.stats.quad_pixels = quad_px as u64;
        self.stats.overdraw = (quad_px / (tw as f64 * th as f64)) as f32;
        let sampled_quad_px = (self.stats.kind_mpx[3] as f64 * 1.0e6) as u64;
        self.work
            .sampled_bytes
            .set(self.work.sampled_bytes.get() + sampled_quad_px * 4);
        if instances.len() > self.instance_cap {
            self.instance_cap = instances.len().next_power_of_two();
            self.instance_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: (self.instance_cap * std::mem::size_of::<Instance>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            bump(&self.work.buffers_created, 1);
        }
        if !instances.is_empty() {
            bump(
                &self.work.bytes_uploaded,
                instances.len() * std::mem::size_of::<Instance>(),
            );
            queue.write_buffer(&self.instance_buf, 0, bytemuck::cast_slice(&instances));
        }

        let text_batches = batches
            .iter()
            .filter(|b| matches!(b, Batch::Text(_)))
            .count();
        while self.text_renderers.len() < text_batches {
            self.text_renderers.push(TextRenderer::new(
                &mut self.atlas,
                &device,
                wgpu::MultisampleState {
                    count: samples,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                None,
            ));
        }
        let mut ti = 0;
        for b in &mut batches {
            if let Batch::Snapshot { key, .. } = b
                && self.text.settling()
            {
                *key = mix(*key, 1);
            }
            if let Batch::Text(items) = b {
                self.stats.texts += items.len();
                let scaled: Vec<TextItem>;
                let items: &[TextItem] = if scale < 1.0 {
                    scaled = items.iter().map(|t| t.scaled(scale)).collect();
                    &scaled
                } else {
                    items
                };
                self.text
                    .prepare(
                        &mut self.text_renderers[ti],
                        &device,
                        &queue,
                        &mut self.atlas,
                        &self.viewport,
                        &mut self.swash,
                        &mut self.moving_glyphs,
                        items,
                    )
                    .map_err(|e| anyhow::anyhow!("text prepare: {e:?}"))?;
                ti += 1;
            }
        }

        let prepare_ms = started.elapsed().as_secs_f32() * 1000.0;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("frame"),
        });
        #[cfg(feature = "hdr")]
        let hdr_path = self.hdr_peak.is_some()
            && self.video_active()
            && present.is_some_and(|(_, f)| f == crate::tonemap::HDR_OUTPUT_FORMAT);
        #[cfg(not(feature = "hdr"))]
        let hdr_path = false;
        #[cfg(feature = "hdr")]
        if hdr_path {
            self.ensure_hdr_video(w, h);
            if self.hdr_composer.is_none() {
                self.hdr_composer = Some(crate::tonemap::HdrComposer::new(
                    &self.gpu.device,
                    crate::tonemap::HDR_OUTPUT_FORMAT,
                ));
            }
        }
        let clear = if hdr_path || self.translucent {
            wgpu::Color::TRANSPARENT
        } else {
            wgpu::Color::BLACK
        };
        let mut first = true;
        if self.layered() {
            let video = self.video.clone();
            let layer_clear = if video.is_some() {
                wgpu::Color::BLACK
            } else {
                wgpu::Color::TRANSPARENT
            };
            let target = if hdr_path {
                #[cfg(feature = "hdr")]
                {
                    self.hdr_video.as_ref().unwrap()
                }
                #[cfg(not(feature = "hdr"))]
                {
                    unreachable!()
                }
            } else {
                self.target.as_ref().unwrap()
            };
            bump(&self.work.passes, 1);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("video"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(layer_clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: self.timer.as_ref().and_then(|t| t.writes("video")),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if hdr_path {
                #[cfg(feature = "hdr")]
                if let Some(video) = &video {
                    video.draw_hdr(
                        &mut pass,
                        w as f32,
                        h as f32,
                        self.hdr_peak.unwrap_or(1000.0),
                    );
                }
            } else {
                if let Some(video) = &video {
                    video.draw(&mut pass, w as f32, h as f32);
                }
                if let Some(layer) = &self.hole_layer {
                    layer.draw(&mut pass, &self.holes, w as f32, h as f32);
                }
                first = false;
            }
        }
        let mut text_i = 0;
        let direct = present.filter(|(_, format)| {
            self.direct_present
                && *format == SCENE_FORMAT
                && !hdr_path
                && !self.layered()
                && samples == 1
                && scale >= 1.0
                && !batches.iter().any(|b| matches!(b, Batch::Snapshot { .. }))
        });
        let mut open: Option<wgpu::RenderPass<'static>> = None;
        let mut draws = 0usize;
        let mut shared = false;

        let mut idx = 0;
        let order: Vec<usize> = (0..batches.len()).collect();
        while idx < order.len() {
            let b = &batches[idx];
            if let Batch::Snapshot { region, key } = b {
                let (region, key) = (*region, *key);
                drop(open.take());
                self.run_blur(&mut encoder, region, key);
                idx += 1;
                continue;
            }
            if open.is_none() {
                let target = self.target.as_ref().unwrap();
                let load = if first {
                    wgpu::LoadOp::Clear(clear)
                } else {
                    wgpu::LoadOp::Load
                };
                first = false;
                bump(&self.work.passes, 1);
                self.work
                    .target_bytes
                    .set(self.work.target_bytes.get() + tw as u64 * th as u64 * 4);
                let (view, resolve) = match (&self.msaa_target, samples > 1, direct) {
                    (_, _, Some((surface, _))) => (surface, None),
                    (Some(m), true, _) => (&m.view, Some(&target.view)),
                    _ => (&target.view, None),
                };
                let pass = encoder
                    .begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("scene"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view,
                            depth_slice: None,
                            resolve_target: resolve,
                            ops: wgpu::Operations {
                                load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: self.timer.as_ref().and_then(|t| t.writes("scene")),
                        occlusion_query_set: None,
                        multiview_mask: None,
                    })
                    .forget_lifetime();
                open = Some(pass);
                shared = false;
            }
            let pass = open.as_mut().unwrap();
            match b {
                Batch::Quads { tex, range, kind } => {
                    pass.set_pipeline(self.ui_pipeline(samples, *kind));
                    if !shared {
                        pass.set_bind_group(0, &self.globals_bind, &[]);
                        pass.set_vertex_buffer(0, self.instance_buf.slice(..));
                        bump(&self.work.bind_group_sets, 1);
                        shared = true;
                    }
                    let bind = if *tex == TextureId::GLASS {
                        self.glass.as_ref().map(|g| &g.result_bind)
                    } else {
                        self.textures.get(tex).map(|t| &t.bind)
                    };
                    let bind = match bind {
                        Some(b) => b,
                        None => &self.textures[&TextureId::WHITE].bind,
                    };
                    pass.set_bind_group(1, bind, &[]);
                    pass.draw(0..4, range.clone());
                    bump(&self.work.pipeline_sets, 1);
                    bump(&self.work.bind_group_sets, 1);
                    draws += 1;
                }
                Batch::Text(_) => {
                    self.text_renderers[text_i]
                        .render(&self.atlas, &self.viewport, pass)
                        .map_err(|e| anyhow::anyhow!("text render: {e:?}"))?;
                    text_i += 1;
                    draws += 1;
                    shared = false;
                }
                Batch::Snapshot { .. } => {}
            }
            idx += 1;
        }
        if first {
            bump(&self.work.passes, 1);
            let target = self.target.as_ref().unwrap();
            let _p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: self.timer.as_ref().and_then(|t| t.writes("clear")),
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        drop(open.take());
        self.stats.draws = draws;

        if let Some((view, format)) = present {
            if hdr_path {
                #[cfg(feature = "hdr")]
                {
                    let video = &self.hdr_video.as_ref().unwrap().view;
                    let ui = &self.target.as_ref().unwrap().view;
                    self.hdr_composer.as_ref().unwrap().compose(
                        &self.gpu.device,
                        &mut encoder,
                        video,
                        ui,
                        view,
                    );
                }
            } else if direct.is_none() || first {
                self.blit(&mut encoder, view, format);
            }
        }
        if let Some(t) = &self.timer {
            t.resolve(&mut encoder);
        }
        let encoded_ms = started.elapsed().as_secs_f32() * 1000.0;
        queue.submit(Some(encoder.finish()));
        let submitted_ms = started.elapsed().as_secs_f32() * 1000.0;
        self.stats.prepare_ms = prepare_ms;
        self.stats.encode_ms = encoded_ms - prepare_ms;
        self.stats.submit_ms = submitted_ms - encoded_ms;
        if let Some(t) = &self.timer {
            self.pass_times = t.read(&device);
        }
        self.atlas.trim();
        self.stats.passes = self.work.passes.get();
        self.stats.pipeline_sets = self.work.pipeline_sets.get();
        self.stats.bind_group_sets = self.work.bind_group_sets.get();
        self.stats.bytes_uploaded = self.work.bytes_uploaded.get();
        self.stats.buffers_created = self.work.buffers_created.get();
        self.stats.bind_groups_created = self.work.bind_groups_created.get();
        self.stats.textures_created = self.work.textures_created.take();
        self.stats.target_bytes_written = self.work.target_bytes.get();
        self.stats.texture_bytes_sampled = self.work.sampled_bytes.get();
        self.stats.cpu_ms = started.elapsed().as_secs_f32() * 1000.0;
        Ok(())
    }

    fn blit(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        format: wgpu::TextureFormat,
    ) {
        if !self.blit_pipelines.contains_key(&format) {
            let p = self
                .gpu
                .device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("blit"),
                    layout: Some(&self.blur_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &self.blit_shader,
                        entry_point: Some("vs_main"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &self.blit_shader,
                        entry_point: Some("fs_main"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                });
            self.blit_pipelines.insert(format, p);
        }
        let pipe = &self.blit_pipelines[&format];
        let src = &self.target.as_ref().unwrap().view;
        self.blur_pass(
            encoder,
            pipe,
            src,
            view,
            None,
            [0.0, 0.0, 2.0, 0.0],
            "present_blit",
        );
    }

    pub fn set_pass_profiling(&mut self, on: bool) {
        self.timer = on
            .then(|| GpuTimer::when_supported(&self.gpu.device, &self.gpu.queue))
            .flatten();
        self.pass_times.clear();
    }

    pub fn pass_profiling(&self) -> bool {
        self.timer.is_some()
    }

    pub fn wait_idle(&self) {
        let t = std::time::Instant::now();
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let _ = t;
    }

    pub fn read_rgba(&mut self) -> Result<(u32, u32, Vec<u8>)> {
        let mut out = Vec::new();
        let (w, h) = self.read_rgba_into(&mut out)?;
        Ok((w, h, out))
    }

    pub fn render_rgba_into(&mut self, painter: &Painter, out: &mut Vec<u8>) -> Result<(u32, u32)> {
        self.render(painter)?;
        self.read_rgba_into(out)
    }

    pub fn readback_buffer_creations(&self) -> u32 {
        self.readback_creations
    }

    pub fn read_rgba_into(&mut self, out: &mut Vec<u8>) -> Result<(u32, u32)> {
        let target = self.target.as_ref().context("nothing rendered")?;
        let (w, h) = target.size;
        let texture = target.texture.clone();
        let bpr = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let needed = (bpr * h) as u64;
        if self.readback.as_ref().is_none_or(|b| b.size() != needed) {
            self.readback = Some(self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("readback"),
                size: needed,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }));
            self.readback_creations += 1;
        }
        let buf = self.readback.as_ref().context("readback buffer")?;
        let mut enc = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bpr),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let t = std::time::Instant::now();
        self.gpu.queue.submit(Some(enc.finish()));
        let slice = buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| anyhow::anyhow!("poll: {e:?}"))?;
        rx.recv()??;
        self.stats.gpu_wait_ms = t.elapsed().as_secs_f32() * 1000.0;
        let data = slice.get_mapped_range()?;
        out.clear();
        for row in 0..h {
            let start = (row * bpr) as usize;
            out.extend_from_slice(&data[start..start + (w * 4) as usize]);
        }
        drop(data);
        buf.unmap();
        Ok((w, h))
    }
}

impl glasswork_paint::TextureUpload for Renderer {
    fn create_texture(&mut self, w: u32, h: u32, rgba: &[u8]) -> TextureId {
        Renderer::create_texture(self, w, h, rgba)
    }

    fn remove_texture(&mut self, id: TextureId) {
        Renderer::remove_texture(self, id)
    }

    fn max_texture_side(&self) -> u32 {
        self.gpu.device.limits().max_texture_dimension_2d
    }

    fn texture_bytes(&self, w: u32, h: u32) -> usize {
        if self.makes_mips(w, h) {
            crate::mips::mip_bytes(w, h)
        } else {
            w as usize * h as usize * 4
        }
    }
}

#[cfg(test)]
mod start_tests {
    use super::*;

    #[test]
    fn a_new_renderer_builds_no_ui_pipeline_until_one_is_drawn() {
        let gpu = std::sync::Arc::new(Gpu::software().unwrap());
        let r = Renderer::with_fonts(gpu, &crate::text::FontSet::new("")).unwrap();
        let built = |r: &Renderer| {
            r.ui_pipelines[&1]
                .iter()
                .filter(|p| p.get().is_some())
                .count()
        };
        assert_eq!(built(&r), 0);
        r.ui_pipeline(1, FLAT_FILL);
        assert_eq!(built(&r), 1);
    }

    #[test]
    fn every_ui_pipeline_still_builds_when_asked_for() {
        let gpu = std::sync::Arc::new(Gpu::software().unwrap());
        let r = Renderer::with_fonts(gpu, &crate::text::FontSet::new("")).unwrap();
        for kind in 0..UI_PIPES.len() {
            r.ui_pipeline(1, kind);
        }
    }
}
