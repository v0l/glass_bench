use super::deform::{DeformRoute, Deformed, Deformer};
use super::ibl::{Ibl, SMOOTHEST_LEVEL};
use super::finish::{Finish, pores, strand_flow};
use super::maps::{tangents, uv_density};
use super::scatter::{Scatter, ScatterTargets, taps};
use super::pass::{COMMON, HDR, Shape, attachment, bind, module};
use super::post::{Composite, Post, Targets, scene_colour};
use super::shade::{
    Cascade, MOST_SHADOWS, Occlusion, OcclusionTargets, Sight, cascade_constants, cascades,
    whole_cascade,
};
use super::stage::{DepthTarget, ScenePrepare, StageView, Stages, SurfaceBuffers};
use super::trace::{self, Frame, Piece, Shot, Target, Traced, Tracer};
use super::{
    Aabb, BatchKey, Camera, Cut, EMPTY, Environment, Image, Look, Material, Painted, Pbr,
    RenderMode, Scene, Style, Trace, V3, View, Viewer, batch_key, batches, depth_range, dot, grow,
    palette, placed, point, rgb, sub, to_linear,
};
use bytemuck::{Pod, Zeroable};
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub(super) const COLOUR: wgpu::TextureFormat = FORMAT;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const SAMPLES: u32 = 4;
pub const OUT_OF_MEMORY: &str = "the GPU is out of memory";

pub fn guarded<T>(device: &wgpu::Device, work: impl FnOnce() -> T) -> Result<T, &'static str> {
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let made = work();
    let (full, invalid) = (popped(memory), popped(validation));
    match (full, invalid) {
        (Some(_), _) => Err(OUT_OF_MEMORY),
        (None, Some(error)) => panic!("wgpu error: {error}"),
        (None, None) => Ok(made),
    }
}

fn popped(scope: wgpu::ErrorScopeGuard) -> Option<wgpu::Error> {
    let mut answer = std::pin::pin!(scope.pop());
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(error) = answer.as_mut().poll(&mut context) {
            return error;
        }
    }
}
const STRIDE: u64 = 512;
const _: () = assert!(std::mem::size_of::<DrawUniform>() <= STRIDE as usize);
const SETTLE: u32 = 16;
const PENUMBRA: f32 = 0.12;
const STRAND_CUTOFF: f32 = 0.5;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    light_proj: [[[f32; 4]; 4]; MOST_SHADOWS],
    cascades: [[f32; 4]; MOST_SHADOWS],
    eye: [f32; 4],
    key: [f32; 4],
    fill: [f32; 4],
    key_radiance: [f32; 4],
    fill_radiance: [f32; 4],
    sky: [f32; 4],
    ground: [f32; 4],
    cap: [f32; 4],
    clip: [f32; 4],
    viewport: [f32; 4],
    forward: [f32; 4],
    debug: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    env: [f32; 4],
    shadow: [f32; 4],
    effects: [f32; 4],
    irradiance: [[f32; 4]; 9],
    globals: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct DrawUniform {
    model: [[f32; 4]; 4],
    normal: [[f32; 4]; 4],
    tint: [f32; 4],
    surface: [f32; 4],
    params: [f32; 4],
    colour: [f32; 4],
    emission: [f32; 4],
    coat: [f32; 4],
    alpha: [f32; 4],
    extra_maps: [f32; 4],
    uv_transform: [f32; 4],
    custom: [f32; 4],
    finish: [f32; 4],
    detail: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    colour: [f32; 3],
    uv: [f32; 2],
    pad: f32,
    pub tangent: [f32; 4],
}

struct Batch {
    finish: Finish,
    metres_per_uv: f32,
    shader: &'static str,
    shader_params: [f32; 4],
    group: usize,
    shading: super::Shading,
    pbr: Pbr,
    texture_tinted: bool,
    texture: Option<usize>,
    normal_map: Option<usize>,
    metal_rough_map: Option<usize>,
    occlusion_map: Option<usize>,
    emission_map: Option<usize>,
    bind: wgpu::BindGroup,
    explicit_colour: bool,
    explicit_material: bool,
    first: u32,
    count: u32,
    aabb: Aabb,
    members: Vec<(usize, Aabb)>,
}

struct Stroke {
    group: usize,
    colour: V3,
    width: f32,
    tinted: bool,
    segments: wgpu::Buffer,
    count: u32,
    aabb: Aabb,
}

struct Uploaded {
    owner: Weak<dyn Any + Send + Sync>,
    vertices: wgpu::Buffer,
    batches: Vec<Batch>,
    strokes: Vec<Stroke>,
    traced: Option<Traced>,
    firsts: Vec<Option<u32>>,
    deformed: Option<Deformed>,
}

#[derive(Clone, PartialEq)]
struct Snapshot {
    scene: u64,
    camera: Camera,
    looks: Vec<Look>,
    cut: Option<Cut>,
    style: Style,
    trace: Trace,
    mode: RenderMode,
    environment: Option<super::EnvironmentLight>,
}

struct Canvas {
    size: [u32; 2],
    large: Option<wgpu::TextureView>,
    multisampled: wgpu::TextureView,
    depth: wgpu::TextureView,
    post: Targets,
    shadow: Option<ShadowMap>,
    surface: Option<SurfaceBuffers>,
    occlusion: Option<OcclusionTargets>,
    scatter: Option<ScatterTargets>,
    frame: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    draws: wgpu::Buffer,
    draw_group: wgpu::BindGroup,
    capacity: u64,
    target: Option<Target>,
    last: Option<Snapshot>,
}

struct Sky {
    owner: Weak<Environment>,
    group: wgpu::BindGroup,
    reflections: wgpu::TextureView,
    traced: Option<trace::SkyBuffers>,
}

const PLAIN: &str = "fn material(p: MaterialPoint) -> MaterialPoint { return p; }";

struct ShadowMap {
    size: u32,
    whole: wgpu::TextureView,
    layers: Vec<wgpu::TextureView>,
}

impl ShadowMap {
    fn new(device: &wgpu::Device, size: u32, layers: u32) -> ShadowMap {
        let shape = Shape {
            layers,
            ..Shape::flat([size, size], DEPTH)
        };
        let texture = attachment(device, "scene3d shadow", shape);
        let view = |dimension, first, count| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                base_array_layer: first,
                array_layer_count: Some(count),
                ..Default::default()
            })
        };
        ShadowMap {
            size,
            whole: view(wgpu::TextureViewDimension::D2Array, 0, layers),
            layers: (0..layers)
                .map(|i| view(wgpu::TextureViewDimension::D2, i, 1))
                .collect(),
        }
    }
}

struct ShaderSet {
    module: wgpu::ShaderModule,
    surface_depth: wgpu::RenderPipeline,
    shadow_depth: wgpu::RenderPipeline,
    buffers: wgpu::RenderPipeline,
    scatter: wgpu::RenderPipeline,
}

impl ShaderSet {
    fn new(
        device: &wgpu::Device,
        depth_layout: &wgpu::PipelineLayout,
        surface_layout: &wgpu::PipelineLayout,
        material: &str,
    ) -> ShaderSet {
        let levels = format!(
            "const SMOOTHEST_LEVEL: f32 = {SMOOTHEST_LEVEL:.1};\nconst SCENE_SAMPLES: u32 = {SAMPLES}u;"
        );
        let parts = [
            COMMON,
            &levels,
            &cascade_constants(),
            include_str!("frame.wgsl"),
            include_str!("shader.wgsl"),
            include_str!("shadow.wgsl"),
            include_str!("finish.wgsl"),
            include_str!("backdrop.wgsl"),
            material,
        ];
        let module = module(device, "scene3d", &parts);
        let depth =
            |vertex| single_sample(device, depth_layout, &module, (vertex, "depth_fragment"), 0);
        let lit = |fragment, colours| {
            let entries = ("surface_vertex", fragment);
            single_sample(device, surface_layout, &module, entries, colours)
        };
        ShaderSet {
            surface_depth: depth("surface_vertex"),
            shadow_depth: depth("shadow_vertex"),
            buffers: lit("buffers_fragment", 3),
            scatter: lit("scatter_fragment", 1),
            module,
        }
    }
}

struct Pipelines {
    frame_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    sky_layout: wgpu::BindGroupLayout,
    light_layout: wgpu::BindGroupLayout,
    depth_layout: wgpu::PipelineLayout,
    backdrop: wgpu::RenderPipeline,
    surface_layout: wgpu::PipelineLayout,
    line_layout: wgpu::PipelineLayout,
    shaders: HashMap<&'static str, ShaderSet>,
    surfaces: HashMap<(&'static str, Fill, i32), wgpu::RenderPipeline>,
    lines: HashMap<bool, wgpu::RenderPipeline>,
}

struct State {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Pipelines,
    ibl: Ibl,
    post: Post,
    occlusion: Occlusion,
    scatter: Scatter,
    pores: wgpu::TextureView,
    clear: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    no_shadow: wgpu::TextureView,
    no_depth: wgpu::TextureView,
    tracer: Option<Tracer>,
    sampler: wgpu::Sampler,
    white: wgpu::TextureView,
    flat: wgpu::TextureView,
    scenes: HashMap<u64, Uploaded>,
    skies: HashMap<u64, Sky>,
    uploads: u64,
    deformer: Deformer,
}

pub struct Renderer3d {
    stages: Stages,
    state: State,
    canvas: Option<Canvas>,
}

impl Renderer3d {
    pub fn new(adapter: &wgpu::Adapter, device: &wgpu::Device, queue: &wgpu::Queue) -> Renderer3d {
        let anisotropic = adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING);
        let pipelines = Pipelines::new(device);
        let tracer = trace::supported(device, adapter).then(|| Tracer::new(device));
        let white = image_view(
            device,
            queue,
            &Image {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            },
        );
        let flat = image_view(
            device,
            queue,
            &Image {
                width: 1,
                height: 1,
                rgba: vec![128, 128, 255, 255],
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene3d image"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: if anisotropic { 8 } else { 1 },
            ..Default::default()
        });
        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("scene3d shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let no_shadow = ShadowMap::new(device, 1, 1).whole;
        Renderer3d {
            stages: Stages::standard(device),
            state: State {
                device: device.clone(),
                queue: queue.clone(),
                pipelines,
                ibl: Ibl::new(device, queue),
                post: Post::new(device),
                occlusion: Occlusion::new(device),
                scatter: Scatter::new(device),
                pores: image_view(device, queue, &pores()),
                clear: image_view(
                    device,
                    queue,
                    &Image {
                        width: 1,
                        height: 1,
                        rgba: vec![0; 4],
                    },
                ),
                shadow_sampler,
                no_shadow,
                no_depth: attachment(device, "scene3d no depth", Shape::flat([1, 1], DEPTH))
                    .create_view(&Default::default()),
                tracer,
                sampler,
                white,
                flat,
                scenes: HashMap::new(),
                skies: HashMap::new(),
                uploads: 0,
                deformer: Deformer::new(adapter),
            },
            canvas: None,
        }
    }

    pub fn stages_mut(&mut self) -> &mut Stages {
        &mut self.stages
    }

    pub fn traces(&self) -> bool {
        self.state.tracer.is_some()
    }

    pub fn hardware_tracing(&self) -> bool {
        self.state.tracer.as_ref().is_some_and(|t| t.hardware)
    }

    #[cfg(test)]
    pub(crate) fn trace_restarts(&self) -> u32 {
        let target = self.canvas.as_ref().and_then(|c| c.target.as_ref());
        target.map_or(0, |t| t.stamp)
    }

    pub fn deform_route<M: Material>(&self, scene: &Scene<M>) -> Option<DeformRoute> {
        Some(self.state.scenes.get(&scene.id)?.deformed.as_ref()?.route)
    }

    pub fn allow_compute_deform(&mut self, allowed: bool) {
        self.state.deformer.allow(allowed);
        for uploaded in self.state.scenes.values_mut() {
            uploaded.deformed = None;
        }
    }

    pub fn uploads(&self) -> u64 {
        self.state.uploads
    }

    pub fn resident_scenes(&self) -> usize {
        self.state.scenes.len()
    }

    pub fn render<M: Material>(
        &mut self,
        viewer: &Viewer<M>,
        target: &wgpu::TextureView,
        size: [u32; 2],
    ) -> Result<Painted, &'static str> {
        let mode = pass_for(viewer).map_or(Mode::Raster, Mode::Live);
        self.run(viewer, target, size, mode)
    }

    pub fn render_rgba<M: Material>(
        &mut self,
        viewer: &Viewer<M>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, &'static str> {
        let trace = pass_for(viewer);
        if trace.is_some() && self.state.tracer.is_none() {
            return Err("this device cannot trace");
        }
        let size = [width.max(1), height.max(1)];
        let descriptor = wgpu::TextureDescriptor {
            label: Some("scene3d offscreen"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        };
        let device = &self.state.device;
        let target = guarded(device, || device.create_texture(&descriptor))?;
        let mode = trace.map_or(Mode::Raster, Mode::Offline);
        self.run(viewer, &target.create_view(&Default::default()), size, mode)?;
        Ok(read_back(&self.state, &target, size))
    }

    fn run<M: Material>(
        &mut self,
        viewer: &Viewer<M>,
        target: &wgpu::TextureView,
        size: [u32; 2],
        mode: Mode,
    ) -> Result<Painted, &'static str> {
        if let Some(error) = viewer.unsupported() {
            return Err(error);
        }
        let size = size.map(|v| v.max(1));
        let most = self.state.device.limits().max_texture_dimension_2d;
        let each = match mode {
            Mode::Raster if !viewer.mode.untouched() => viewer
                .effects
                .supersample
                .clamp(1, (most / size[0].max(size[1])).max(1)),
            _ => 1,
        };
        let size = size.map(|v| v * each);
        self.state.scenes.retain(|_, u| u.owner.strong_count() > 0);
        self.state.skies.retain(|_, s| s.owner.strong_count() > 0);
        if self.canvas.as_ref().is_some_and(|c| c.size != size) {
            self.release();
        }
        let device = self.state.device.clone();
        let painted = guarded(&device, || {
            let canvas = self.canvas.get_or_insert_with(|| self.state.canvas(size));
            if each > 1 && canvas.large.is_none() {
                let shape = Shape::flat(size, FORMAT);
                let large = attachment(&self.state.device, "scene3d supersampled", shape);
                canvas.large = Some(large.create_view(&Default::default()));
            }
            draw(
                &mut self.state,
                canvas,
                &mut self.stages,
                viewer,
                (target, each),
                mode,
            )
        });
        if painted.is_err() {
            self.state.scenes.clear();
            self.state.skies.clear();
            self.release();
        }
        painted
    }

    pub fn release(&mut self) {
        self.canvas = None;
        self.stages.release();
        let _ = self.state.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

fn uniform_entry(binding: u32, dynamic: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: None,
        },
        count: None,
    }
}

fn texture_entry(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl Pipelines {
    fn new(device: &wgpu::Device) -> Pipelines {
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene3d frame"),
            entries: &[uniform_entry(0, false)],
        });
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene3d draw"),
            entries: &[uniform_entry(0, true)],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene3d texture"),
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
                texture_entry(2, true),
                texture_entry(3, true),
                texture_entry(4, true),
                texture_entry(5, true),
                texture_entry(6, true),
            ],
        });
        let sky_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene3d sky"),
            entries: &[texture_entry(1, false)],
        });
        let sampler_entry = |binding, kind| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(kind),
            count: None,
        };
        let view_entry = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension,
                multisampled: false,
            },
            count: None,
        };
        let light_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene3d light"),
            entries: &[
                view_entry(
                    0,
                    wgpu::TextureSampleType::Float { filterable: true },
                    wgpu::TextureViewDimension::Cube,
                ),
                texture_entry(1, true),
                view_entry(
                    2,
                    wgpu::TextureSampleType::Depth,
                    wgpu::TextureViewDimension::D2Array,
                ),
                sampler_entry(3, wgpu::SamplerBindingType::Comparison),
                texture_entry(4, true),
                sampler_entry(5, wgpu::SamplerBindingType::Filtering),
                texture_entry(6, true),
                view_entry(
                    7,
                    wgpu::TextureSampleType::Depth,
                    wgpu::TextureViewDimension::D2,
                ),
            ],
        });
        let surface_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene3d surfaces"),
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(&draw_layout),
                Some(&texture_layout),
                Some(&light_layout),
            ],
            immediate_size: 0,
        });
        let depth_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene3d depth"),
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(&draw_layout),
                Some(&texture_layout),
            ],
            immediate_size: 0,
        });
        let line_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene3d lines"),
            bind_group_layouts: &[Some(&frame_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let plain = ShaderSet::new(device, &depth_layout, &surface_layout, PLAIN);
        let module = &plain.module;
        let backdrop_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene3d backdrop"),
            bind_group_layouts: &[Some(&frame_layout), Some(&sky_layout)],
            immediate_size: 0,
        });
        let backdrop = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene3d backdrop"),
            layout: Some(&backdrop_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("fullscreen_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("backdrop_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        Pipelines {
            frame_layout,
            draw_layout,
            texture_layout,
            sky_layout,
            light_layout,
            depth_layout,
            backdrop,
            surface_layout,
            line_layout,
            shaders: HashMap::from([(PLAIN, plain)]),
            surfaces: HashMap::new(),
            lines: HashMap::new(),
        }
    }

    fn surface(&mut self, device: &wgpu::Device, shader: &'static str, fill: Fill, bias: i32) {
        let set = self.shaders.entry(shader).or_insert_with(|| {
            ShaderSet::new(device, &self.depth_layout, &self.surface_layout, shader)
        });
        self.surfaces
            .entry((shader, fill, bias))
            .or_insert_with(|| {
                pipeline(
                    device,
                    &self.surface_layout,
                    &set.module,
                    ("surface_vertex", fill.fragment()),
                    VERTICES,
                    fill,
                    wgpu::DepthBiasState {
                        constant: 1,
                        slope_scale: bias as f32 / 100.0,
                        clamp: 0.0,
                    },
                )
            });
    }

    fn line(&mut self, device: &wgpu::Device, see_through: bool) -> &wgpu::RenderPipeline {
        let (layout, module) = (&self.line_layout, &self.shaders[PLAIN].module);
        self.lines.entry(see_through).or_insert_with(|| {
            let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
            pipeline(
                device,
                layout,
                module,
                ("line_vertex", "line_fragment"),
                wgpu::VertexBufferLayout {
                    array_stride: 24,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                },
                if see_through {
                    Fill::SeeThrough
                } else {
                    Fill::Opaque
                },
                wgpu::DepthBiasState::default(),
            )
        })
    }
}

const fn attribute(
    shader_location: u32,
    format: wgpu::VertexFormat,
    offset: u64,
) -> wgpu::VertexAttribute {
    wgpu::VertexAttribute {
        format,
        offset,
        shader_location,
    }
}

const VERTICES: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &[
        attribute(0, wgpu::VertexFormat::Float32x3, 0),
        attribute(1, wgpu::VertexFormat::Float32x3, 12),
        attribute(2, wgpu::VertexFormat::Float32x3, 24),
        attribute(3, wgpu::VertexFormat::Float32x2, 36),
        attribute(4, wgpu::VertexFormat::Float32x4, 48),
    ],
};

fn single_sample(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    (vertex, fragment): (&str, &str),
    colours: usize,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vertex),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &[Some(VERTICES)],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &vec![Some(HDR.into()); colours],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Fill {
    Opaque,
    SeeThrough,
    DepthOnly,
    Additive,
    Covered,
    Fringe,
}

impl Fill {
    fn fragment(self) -> &'static str {
        match self {
            Fill::Covered => "coverage_fragment",
            Fill::Fringe => "fringe_fragment",
            _ => "surface_fragment",
        }
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    (vertex, fragment): (&str, &str),
    buffer: wgpu::VertexBufferLayout,
    fill: Fill,
    bias: wgpu::DepthBiasState,
) -> wgpu::RenderPipeline {
    let keep = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let blend = match fill {
        Fill::SeeThrough | Fill::Fringe => Some(wgpu::BlendState {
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
        }),
        Fill::Additive => Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: keep,
        }),
        Fill::Opaque | Fill::DepthOnly | Fill::Covered => None,
    };
    let write_mask = match fill {
        Fill::DepthOnly => wgpu::ColorWrites::empty(),
        _ => wgpu::ColorWrites::ALL,
    };
    let (depth_write, depth_compare) = match fill {
        Fill::Opaque | Fill::DepthOnly | Fill::Covered => (true, wgpu::CompareFunction::Less),
        Fill::SeeThrough | Fill::Fringe => (false, wgpu::CompareFunction::Less),
        Fill::Additive => (false, wgpu::CompareFunction::Always),
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vertex),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &[Some(buffer)],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: HDR,
                blend,
                write_mask,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(depth_write),
            depth_compare: Some(depth_compare),
            stencil: Default::default(),
            bias,
        }),
        multisample: wgpu::MultisampleState {
            count: SAMPLES,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    })
}

fn mip_levels(image: &Image) -> Vec<(u32, u32, Vec<u8>)> {
    let mut levels = vec![(image.width as u32, image.height as u32, image.rgba.clone())];
    while levels.len() < 12 {
        let (w, h, data) = levels.last().expect("first level");
        if *w == 1 && *h == 1 {
            break;
        }
        let (nw, nh) = ((*w / 2).max(1), (*h / 2).max(1));
        let mut next = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for k in 0..4 {
                    let mut sum = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(w - 1);
                        let sy = (y * 2 + dy).min(h - 1);
                        sum += data[((sy * w + sx) * 4 + k) as usize] as u32;
                    }
                    next[((y * nw + x) * 4 + k) as usize] = ((sum + 2) / 4) as u8;
                }
            }
        }
        levels.push((nw, nh, next));
    }
    levels
}

fn image_view(device: &wgpu::Device, queue: &wgpu::Queue, image: &Image) -> wgpu::TextureView {
    let image = if image.width == 0
        || image.height == 0
        || image.rgba.len() < image.width * image.height * 4
    {
        &Image {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        }
    } else {
        image
    };
    let levels = mip_levels(image);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene3d image"),
        size: wgpu::Extent3d {
            width: image.width as u32,
            height: image.height as u32,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: COLOUR,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, (w, h, data)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(*h),
            },
            wgpu::Extent3d {
                width: *w,
                height: *h,
                depth_or_array_layers: 1,
            },
        );
    }
    texture.create_view(&Default::default())
}

fn material_group(
    state: &State,
    views: &[wgpu::TextureView],
    maps: [Option<usize>; 5],
    explicit_lod: Option<u32>,
    detail: &wgpu::TextureView,
) -> wgpu::BindGroup {
    let view = |m: Option<usize>, blank| m.and_then(|i| views.get(i)).unwrap_or(blank);
    let [colour, normal, metal_rough, occlusion, emission] = maps;
    let entries = [
        (0, view(colour, &state.white)),
        (2, view(normal, &state.flat)),
        (3, view(metal_rough, &state.white)),
        (4, view(occlusion, &state.white)),
        (5, view(emission, &state.white)),
        (6, detail),
    ];
    let mut bound: Vec<wgpu::BindGroupEntry> = entries
        .iter()
        .map(|(binding, view)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: wgpu::BindingResource::TextureView(view),
        })
        .collect();
    let explicit_sampler =
        explicit_lod.map(|lod| super::explicit_image::explicit_sampler(&state.device, lod));
    bound.push(wgpu::BindGroupEntry {
        binding: 1,
        resource: wgpu::BindingResource::Sampler(
            explicit_sampler.as_ref().unwrap_or(&state.sampler),
        ),
    });
    state.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene3d material"),
        layout: &state.pipelines.texture_layout,
        entries: &bound,
    })
}

fn four(v: V3, w: f32) -> [f32; 4] {
    [v[0], v[1], v[2], w]
}

fn vertex_buffer(state: &State, label: &str, bytes: &[u8]) -> wgpu::Buffer {
    let buffer = state.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (bytes.len() as u64)
            .next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT)
            .max(4),
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    state.queue.write_buffer(&buffer, 0, bytes);
    buffer
}

struct Gathered<M> {
    key: BatchKey<M>,
    vertices: Vec<Vertex>,
    aabb: Aabb,
    members: Vec<(usize, usize, Aabb)>,
}

fn gather<M: Material>(scene: &Scene<M>) -> Vec<Gathered<M>> {
    let (ids, count) = batches(scene);
    let mut out: Vec<Option<Gathered<M>>> = (0..count).map(|_| None).collect();
    for (index, (s, id)) in scene.surfaces.iter().zip(ids).enumerate() {
        let Some(id) = id else { continue };
        let key = batch_key(scene, s);
        let g = out[id].get_or_insert_with(|| Gathered {
            key,
            vertices: Vec::new(),
            aabb: EMPTY,
            members: Vec::new(),
        });
        let start = g.vertices.len();
        let mut own = EMPTY;
        let linear = |c: V3| c.map(|c| to_linear((c.clamp(0.0, 1.0) * 255.0).round() / 255.0));
        let colour = linear(s.colour);
        let painted = s.colours.len() >= s.positions.len();
        let tangents = if key.2[1].is_some() || s.material.finish() != Finish::Plain {
            tangents(s)
        } else {
            Vec::new()
        };
        for (i, p) in s
            .positions
            .iter()
            .take(s.positions.len() / 3 * 3)
            .enumerate()
        {
            grow(&mut own, *p);
            g.vertices.push(Vertex {
                position: *p,
                normal: s.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]),
                colour: if painted {
                    linear(s.colours[i])
                } else {
                    colour
                },
                uv: s.uvs.get(i).copied().unwrap_or_default(),
                pad: 0.0,
                tangent: tangents.get(i).copied().unwrap_or_default(),
            });
        }
        grow(&mut g.aabb, own.0);
        grow(&mut g.aabb, own.1);
        g.members.push((index, start, own));
    }
    out.into_iter().flatten().collect()
}

fn upload<M: Material>(state: &State, shared: &Arc<Scene<M>>) -> Uploaded {
    let scene: &Scene<M> = shared;
    let held: Arc<dyn Any + Send + Sync> = shared.clone();
    scene
        .validate_explicit_images()
        .expect("invalid explicit scene images");
    let device = &state.device;
    let views: Vec<wgpu::TextureView> = scene
        .images
        .iter()
        .enumerate()
        .map(|(index, image)| match scene.explicit_images.get(&index) {
            Some(explicit) => {
                explicit
                    .upload(device, &state.queue)
                    .expect("validated explicit GPU image")
                    .view
            }
            None => image_view(device, &state.queue, image),
        })
        .collect();
    let gathered = gather(scene);
    let mut all: Vec<Vertex> = Vec::new();
    let mut batches = Vec::with_capacity(gathered.len());
    let limits = device.limits();
    let budget = if state.tracer.is_some() {
        limits
            .max_buffer_size
            .min(limits.max_storage_buffer_binding_size)
    } else {
        limits.max_buffer_size
    };
    let fits = (budget / std::mem::size_of::<Vertex>() as u64) as usize;
    let mut dropped = 0usize;
    let mut full = false;
    let mut firsts = vec![None; scene.surfaces.len()];
    let mut flows: HashMap<usize, wgpu::TextureView> = HashMap::new();
    for g in gathered {
        full = full || all.len() + g.vertices.len() > fits;
        if full {
            dropped += g.vertices.len() / 3;
            continue;
        }
        for (surface, start, _) in &g.members {
            firsts[*surface] = Some((all.len() + start) as u32);
        }
        let (group, material, maps) = g.key;
        let [
            texture,
            normal_map,
            metal_rough_map,
            occlusion_map,
            emission_map,
        ] = maps;
        let flow = texture
            .filter(|_| material.finish().is_hair())
            .and_then(|i| Some((i, scene.images.get(i)?)))
            .map(|(i, image)| {
                let made = || image_view(device, &state.queue, &strand_flow(image));
                flows.entry(i).or_insert_with(made).clone()
            });
        let detail = match (&flow, material.finish()) {
            (Some(flow), _) => flow,
            (None, Finish::Skin { .. }) => &state.pores,
            _ => &state.clear,
        };
        batches.push(Batch {
            finish: material.finish(),
            metres_per_uv: uv_density(
                g.vertices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| [0, 1, 2].map(|k| (t[k].position, t[k].uv))),
            ),
            shader: material.shader().unwrap_or(PLAIN),
            shader_params: material.shader_params(),
            group,
            shading: material.shading(),
            pbr: material.pbr(),
            texture_tinted: material.tints_texture(),
            texture,
            normal_map,
            metal_rough_map,
            occlusion_map,
            emission_map,
            bind: material_group(state, &views, maps, {
                let explicit = maps.map(|i| i.and_then(|i| scene.explicit_images.get(&i)));
                explicit.iter().any(Option::is_some).then(|| {
                    super::explicit_image::explicit_material_lod_with_extras(explicit)
                        .expect("validated material")
                })
            }, detail),
            explicit_colour: texture.is_some_and(|i| scene.explicit_images.contains_key(&i)),
            explicit_material: maps
                .iter()
                .flatten()
                .any(|i| scene.explicit_images.contains_key(i)),
            first: all.len() as u32,
            count: g.vertices.len() as u32,
            aabb: g.aabb,
            members: g.members.iter().map(|(i, _, own)| (*i, *own)).collect(),
        });
        all.extend(g.vertices);
    }
    if dropped > 0 {
        eprintln!(
            "scene3d: scene needs more than this GPU's {} MiB buffer limit, leaving out {dropped} of {} triangles",
            budget >> 20,
            dropped + all.len() / 3
        );
    }
    let mut usage =
        wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC;
    if let Some(tracer) = &state.tracer {
        usage |= wgpu::BufferUsages::STORAGE;
        if tracer.hardware {
            usage |= wgpu::BufferUsages::BLAS_INPUT;
        }
    }
    let bytes: &[u8] = bytemuck::cast_slice(&all);
    let vertices = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scene3d surfaces"),
        size: (bytes.len() as u64).next_multiple_of(16).max(48),
        usage,
        mapped_at_creation: false,
    });
    state.queue.write_buffer(&vertices, 0, bytes);
    let strokes = scene
        .lines
        .iter()
        .filter(|l| !l.segments.is_empty())
        .map(|l| {
            let mut aabb = EMPTY;
            for [a, b] in &l.segments {
                grow(&mut aabb, *a);
                grow(&mut aabb, *b);
            }
            Stroke {
                group: l.group,
                colour: l.colour,
                width: l.width,
                tinted: l.material.shading().tinted,
                count: l.segments.len() as u32,
                segments: vertex_buffer(state, "scene3d lines", bytemuck::cast_slice(&l.segments)),
                aabb,
            }
        })
        .collect();
    Uploaded {
        owner: Arc::downgrade(&held),
        vertices,
        batches,
        strokes,
        traced: None,
        firsts,
        deformed: None,
    }
}

fn trace_scene<M: Material>(
    state: &State,
    tracer: &Tracer,
    scene: &Scene<M>,
    uploaded: &Uploaded,
) -> Traced {
    let gathered = gather(scene);
    let triangles: Vec<Vec<[V3; 3]>> = gathered
        .iter()
        .map(|g| {
            g.vertices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| [t[0].position, t[1].position, t[2].position])
                .collect()
        })
        .collect();
    let pieces: Vec<Piece> = uploaded
        .batches
        .iter()
        .zip(&triangles)
        .map(|(b, triangles)| Piece {
            first: b.first,
            count: b.count,
            maps: [b.texture, b.normal_map, b.metal_rough_map],
            shading: b.shading,
            pbr: b.pbr,
            triangles,
        })
        .collect();
    Traced::new(
        tracer,
        &state.device,
        &state.queue,
        &uploaded.vertices,
        &pieces,
        &scene.images,
    )
}

pub(super) fn columns(m: &[f32; 16]) -> [[f32; 4]; 4] {
    [
        [m[0], m[1], m[2], m[3]],
        [m[4], m[5], m[6], m[7]],
        [m[8], m[9], m[10], m[11]],
        [m[12], m[13], m[14], m[15]],
    ]
}

pub(super) fn normal_matrix(m: &[f32; 16]) -> [[f32; 4]; 4] {
    let a = [[m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]];
    let cof = |r: usize, c: usize| {
        let (r0, r1) = ((r + 1) % 3, (r + 2) % 3);
        let (c0, c1) = ((c + 1) % 3, (c + 2) % 3);
        a[r0][c0] * a[r1][c1] - a[r0][c1] * a[r1][c0]
    };
    let det = a[0][0] * cof(0, 0) + a[0][1] * cof(0, 1) + a[0][2] * cof(0, 2);
    let inv = if det.abs() > 1.0e-20 { 1.0 / det } else { 1.0 };
    let n = |r: usize, c: usize| cof(r, c) * inv;
    [
        [n(0, 0), n(1, 0), n(2, 0), 0.0],
        [n(0, 1), n(1, 1), n(2, 1), 0.0],
        [n(0, 2), n(1, 2), n(2, 2), 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn view_projection(vw: &View, size: [u32; 2], ortho: bool, near: f32, far: f32) -> [[f32; 4]; 4] {
    let (w, h) = (size[0] as f32, size[1] as f32);
    let row = |axis: V3| [axis[0], axis[1], axis[2], -dot(axis, vw.eye)];
    let (x, y, d) = (row(vw.right), row(vw.up), row(vw.forward));
    let one = [0.0, 0.0, 0.0, 1.0];
    let scaled = |r: [f32; 4], k: f32| r.map(|v| v * k);
    let span = (far - near).max(1.0e-12);
    let rows = if ortho {
        let half_h = h * 0.5 * vw.dist / vw.focal;
        let half_w = half_h * w / h;
        let z = std::array::from_fn(|i| (d[i] - near * one[i]) / span);
        [scaled(x, 1.0 / half_w), scaled(y, 1.0 / half_h), z, one]
    } else {
        let t = (vw.fov_y * 0.5).tan();
        let z = std::array::from_fn(|i| far / span * d[i] - far * near / span * one[i]);
        [scaled(x, 1.0 / (t * w / h)), scaled(y, 1.0 / t), z, d]
    };
    std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]))
}

impl State {
    fn canvas(&self, size: [u32; 2]) -> Canvas {
        let view = |label, format| {
            attachment(
                &self.device,
                label,
                Shape {
                    samples: SAMPLES,
                    ..Shape::flat(size, format)
                },
            )
            .create_view(&Default::default())
        };
        let multisampled = view("scene3d multisampled", HDR);
        let frame = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene3d frame"),
            layout: &self.pipelines.frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        let (draws, draw_group) = self.draw_buffer(16);
        Canvas {
            size,
            large: None,
            post: self.post.targets(&self.device, size, &multisampled),
            multisampled,
            depth: view("scene3d depth", DEPTH),
            shadow: None,
            surface: None,
            occlusion: None,
            scatter: None,
            frame,
            frame_group,
            draws,
            draw_group,
            capacity: 16,
            target: None,
            last: None,
        }
    }

    fn draw_buffer(&self, capacity: u64) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d draws"),
            size: capacity * STRIDE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene3d draws"),
            layout: &self.pipelines.draw_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<DrawUniform>() as u64),
                }),
            }],
        });
        (buffer, group)
    }

    fn prepare<M: Material>(&mut self, viewer: &Viewer<M>, traced: bool) {
        let scene = &viewer.scene;
        if !self.scenes.contains_key(&scene.id) {
            let uploaded = upload(self, scene);
            self.scenes.insert(scene.id, uploaded);
            self.uploads += 1;
        }
        let uploaded = &self.scenes[&scene.id];
        if traced
            && uploaded.traced.is_none()
            && !uploaded.batches.is_empty()
            && let Some(tracer) = &self.tracer
        {
            let made = trace_scene(self, tracer, scene, uploaded);
            self.scenes.get_mut(&scene.id).expect("uploaded").traced = Some(made);
        }
        if let Some(light) = &viewer.environment {
            let map = &light.map;
            if !self.skies.contains_key(&map.id()) {
                let (group, reflections) = self.sky(map);
                let sky = Sky {
                    owner: Arc::downgrade(map),
                    group,
                    reflections,
                    traced: None,
                };
                self.skies.insert(map.id(), sky);
            }
            let sky = self.skies.get_mut(&map.id()).expect("sky");
            if traced
                && sky.traced.is_none()
                && let Some(tracer) = &self.tracer
            {
                sky.traced = Some(tracer.sky(&self.device, &self.queue, map));
            }
        }
    }

    fn sky(&self, map: &super::Environment) -> (wgpu::BindGroup, wgpu::TextureView) {
        let (w, h) = (map.width() as u32, map.height() as u32);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scene3d sky"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let texels: Vec<[f32; 4]> = map.rgb().iter().map(|c| [c[0], c[1], c[2], 1.0]).collect();
        self.queue.write_texture(
            texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 16),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&Default::default());
        let resource = [(1, wgpu::BindingResource::TextureView(&view))];
        let group = bind(&self.device, &self.pipelines.sky_layout, &resource);
        (
            group,
            self.ibl.prefilter(&self.device, &self.queue, &view, w),
        )
    }
}

enum Kind {
    Batch(usize),
    Stroke(usize),
}

struct Item {
    kind: Kind,
    strands: bool,
    see_through: bool,
    distance: f32,
}

enum Mode {
    Raster,
    Live(Trace),
    Offline(Trace),
}

fn tracing(state: &State, viewer: &Viewer<impl Material>, mode: &Mode) -> Option<Trace> {
    let trace = match mode {
        Mode::Raster => None,
        Mode::Live(t) | Mode::Offline(t) => Some(*t),
    }?;
    let uploaded = state.scenes.get(&viewer.scene.id)?;
    (state.tracer.is_some() && uploaded.traced.is_some()).then_some(Trace {
        samples: trace.samples.max(1),
        per_frame: trace.per_frame.max(1),
        bounces: trace.bounces.max(1),
    })
}

fn posed_bounds<M: Material>(viewer: &Viewer<M>, batch: &Batch) -> Aabb {
    if viewer.rigs.is_empty() {
        return batch.aabb;
    }
    let mut out = EMPTY;
    for (surface, still) in &batch.members {
        let own = viewer
            .rig_part(*surface)
            .map_or(*still, |(posed, part)| posed.bounds(part));
        grow(&mut out, own.0);
        grow(&mut out, own.1);
    }
    out
}

fn draw<M: Material>(
    state: &mut State,
    canvas: &mut Canvas,
    stages: &mut Stages,
    viewer: &Viewer<M>,
    (output, each): (&wgpu::TextureView, u32),
    mode: Mode,
) -> Painted {
    let ppp = viewer.line_scale * each as f32;
    let wants = !matches!(mode, Mode::Raster);
    state.prepare(viewer, wants);
    let trace = tracing(state, viewer, &mode);
    let size = canvas.size;
    let scene = &viewer.scene;
    let style: Style = viewer.style;
    let vw = viewer.view(point(size[0] as f32, size[1] as f32));
    let selected = rgb(style.selected);
    let effects = viewer.effects;
    let mut draws: Vec<DrawUniform> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut corners: Vec<[V3; 8]> = Vec::new();
    let mut widest: f32 = 0.0;
    let uploaded = &state.scenes[&scene.id];
    let distance = |box_: &[V3; 8]| {
        let centre = box_.iter().fold([0.0; 3], |a, p| {
            [a[0] + p[0] / 8.0, a[1] + p[1] / 8.0, a[2] + p[2] / 8.0]
        });
        let d = sub(centre, vw.eye);
        dot(d, d)
    };
    for (i, batch) in uploaded.batches.iter().enumerate() {
        let look = viewer.look(batch.group);
        if !look.visible() {
            continue;
        }
        let opacity = look.opacity.min(1.0) * batch.pbr.raster_opacity();
        let tint = if look.selected && batch.shading.tinted {
            [selected[0], selected[1], selected[2], style.selected_tint]
        } else {
            [0.0; 4]
        };
        let (s, p) = (batch.shading, batch.pbr);
        let flag = |on: bool| if on { 1.0 } else { 0.0 };
        let strands = opacity >= 1.0
            && viewer.mode == RenderMode::Shaded
            && batch.finish.is_hair()
            && p.alpha != super::AlphaMode::Opaque;
        let finish = batch.finish.packed();
        let detail = match batch.finish {
            Finish::Skin {
                detail,
                detail_size,
                ..
            } if effects.detail && detail_size > 0.0 => {
                let [u, v, ..] = p.uv_transform;
                let mapped = (u * v).abs().sqrt().max(1.0e-6);
                [batch.metres_per_uv / detail_size / mapped, detail, 0.0, 0.0]
            }
            _ => [0.0; 4],
        };
        draws.push(DrawUniform {
            custom: batch.shader_params,
            finish,
            detail,
            uv_transform: p.uv_transform,
            model: columns(&look.placement),
            normal: normal_matrix(&look.placement),
            tint,
            surface: [p.roughness, p.metallic, p.specular, flag(s.capped)],
            params: [
                opacity,
                if batch.explicit_colour {
                    2.0
                } else {
                    flag(batch.texture.is_some())
                },
                0.0,
                flag(batch.normal_map.is_some()),
            ],
            colour: match viewer.mode {
                RenderMode::Groups => four(palette(batch.group), 1.0),
                RenderMode::Batches => four(palette(i), 1.0),
                _ => [0.0; 4],
            },
            emission: four(p.emission, p.normal_scale),
            extra_maps: [
                flag(batch.occlusion_map.is_some()),
                p.occlusion_strength,
                if batch.emission_map.is_none() {
                    0.0
                } else if batch.explicit_material {
                    2.0
                } else {
                    1.0
                },
                flag(batch.texture_tinted),
            ],
            coat: [
                p.clearcoat,
                p.clearcoat_roughness,
                flag(batch.metal_rough_map.is_some()),
                flag(batch.explicit_material),
            ],
            alpha: match p.alpha {
                super::AlphaMode::Opaque => [0.0, 1.0, 0.0, 0.0],
                super::AlphaMode::Blend if strands => [2.0, p.base_alpha, STRAND_CUTOFF, 0.0],
                super::AlphaMode::Blend => [1.0, p.base_alpha, 0.0, 0.0],
                super::AlphaMode::Mask { cutoff } => [2.0, p.base_alpha, cutoff, 0.0],
            },
        });
        let box_ = placed(&posed_bounds(viewer, batch), &look);
        items.push(Item {
            kind: Kind::Batch(i),
            strands,
            see_through: opacity < 1.0 || (p.alpha == super::AlphaMode::Blend && !strands),
            distance: distance(&box_),
        });
        corners.push(box_);
    }
    for (i, stroke) in uploaded.strokes.iter().enumerate() {
        let look = viewer.look(stroke.group);
        if !look.visible() || !viewer.edges {
            continue;
        }
        let opacity = (look.opacity * 1.5).min(1.0);
        let colour = if look.selected && stroke.tinted {
            selected
        } else {
            stroke.colour
        };
        let pixels = stroke.width * ppp;
        widest = widest.max(pixels);
        draws.push(DrawUniform {
            model: columns(&look.placement),
            normal: normal_matrix(&look.placement),
            tint: [0.0; 4],
            surface: [0.0; 4],
            params: [opacity, 0.0, pixels, 0.0],
            colour: [colour[0], colour[1], colour[2], 1.0],
            emission: [0.0; 4],
            extra_maps: [0.0; 4],
            uv_transform: [1., 1., 0., 0.],
            custom: [0.0; 4],
            finish: [0.0; 4],
            detail: [0.0; 4],
            coat: [0.0; 4],
            alpha: [0.0; 4],
        });
        let box_ = placed(&stroke.aabb, &look);
        items.push(Item {
            kind: Kind::Stroke(i),
            strands: false,
            see_through: opacity < 1.0,
            distance: distance(&box_),
        });
        corners.push(box_);
    }
    let custom: Vec<[V3; 8]> = stages
        .scene
        .iter()
        .filter_map(|s| s.bounds())
        .map(|(lo, hi)| {
            std::array::from_fn(|i| {
                std::array::from_fn(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] })
            })
        })
        .collect();
    corners.extend(&custom);
    let (near, far) = depth_range(&corners, &vw, viewer.camera.ortho);
    let clip = viewer
        .cut
        .map(|c| [c.normal[0], c.normal[1], c.normal[2], c.offset]);
    let lighting = &style.lighting;
    let untouched = viewer.mode.untouched();
    let solid: Vec<usize> = (0..items.len())
        .filter(|i| matches!(items[*i].kind, Kind::Batch(_)) && !items[*i].see_through)
        .collect();
    let realtime = !untouched && !(solid.is_empty() && stages.scene.is_empty());
    let key_lit = lighting.key.radiance().iter().any(|v| *v > 0.0);
    let shadow_size = (realtime && effects.shadows && key_lit).then(|| {
        effects
            .shadow_size
            .clamp(64, state.device.limits().max_texture_dimension_2d)
    });
    let occluded = realtime && effects.occlusion && effects.occlusion_radius > 0.0;
    let touching = realtime && key_lit && effects.contact_shadows > 0.0;
    let skins: Vec<(usize, usize)> = solid
        .iter()
        .filter_map(|i| match items[*i].kind {
            Kind::Batch(b) => uploaded.batches[b].finish.is_skin().then_some((*i, b)),
            Kind::Stroke(_) => None,
        })
        .collect();
    let scattering = if matches!(mode, Mode::Raster)
        && viewer.mode == RenderMode::Shaded
        && !skins.is_empty()
    {
        taps(effects.scatter)
    } else {
        0
    };
    let toward = lighting.direction(&lighting.key, &vw);
    let softness = lighting.key.spread.max(0.0) * scene.radius * PENUMBRA;
    let sight = Sight {
        view: &vw,
        ortho: viewer.camera.ortho,
        size,
        near,
        far,
    };
    let lights = shadow_size.map_or(Vec::new(), |texels| {
        cascades(&corners, toward, texels, softness, &sight)
    });
    let filling = lighting.fill.radiance().iter().any(|v| *v > 0.0);
    let fill_layer = shadow_size
        .filter(|_| effects.fill_shadows && filling)
        .and_then(|texels| {
            let toward = lighting.direction(&lighting.fill, &vw);
            whole_cascade(&corners, toward, texels)
        });
    let key_layers = lights.len();
    let lights: Vec<Cascade> = lights.into_iter().chain(fill_layer).collect();
    let screening = matches!(mode, Mode::Raster)
        && shadow_size.is_some()
        && (effects.soft_shadows || touching);
    let frame = FrameUniform {
        light_proj: std::array::from_fn(|i| lights.get(i).map_or([[0.0; 4]; 4], |c| c.matrix)),
        cascades: std::array::from_fn(|i| {
            lights.get(i).map_or([0.0; 4], |c| {
                let texel = 2.0 * c.radius / shadow_size.unwrap_or(1) as f32;
                let light = if i < key_layers {
                    &lighting.key
                } else {
                    &lighting.fill
                };
                let spread = light.spread.max(0.0);
                let penumbra = (spread * scene.radius * PENUMBRA).max(texel * 1.5);
                [
                    c.far,
                    penumbra + texel * 1.5,
                    penumbra * 0.5 / c.radius,
                    spread,
                ]
            })
        }),
        globals: viewer.globals,
        shadow: [
            key_layers as f32,
            if effects.soft_shadows { 1.0 } else { 0.0 },
            if screening { 1.0 } else { 0.0 },
            scene.radius * effects.occlusion_radius,
        ],
        effects: [
            if occluded { 1.0 } else { 0.0 },
            if untouched { 1.0 } else { 0.0 },
            if effects.bloom > 0.0 { 1.0 } else { 0.0 },
            scattering as f32,
        ],
        irradiance: viewer
            .environment
            .as_ref()
            .map_or([[0.0; 4]; 9], |e| e.map.irradiance().map(|c| four(c, 0.0))),
        view_proj: view_projection(&vw, size, viewer.camera.ortho, near, far),
        eye: [vw.eye[0], vw.eye[1], vw.eye[2], 1.0],
        key: four(lighting.direction(&lighting.key, &vw), lighting.exposure),
        fill: four(
            lighting.direction(&lighting.fill, &vw),
            if touching {
                scene.radius * effects.contact_shadows
            } else {
                0.0
            },
        ),
        key_radiance: four(lighting.key.radiance(), lighting.key.spread.max(0.0)),
        fill_radiance: four(
            lighting.fill.radiance(),
            if lights.len() > key_layers {
                lights.len() as f32
            } else {
                0.0
            },
        ),
        sky: four(viewer.ambient().0, 0.0),
        ground: four(viewer.ambient().1, 0.0),
        cap: {
            let c = rgb(style.cap);
            [c[0], c[1], c[2], 1.0]
        },
        clip: clip.unwrap_or([0.0, 0.0, 1.0, 0.0]),
        viewport: [
            size[0] as f32,
            size[1] as f32,
            if clip.is_some() { 1.0 } else { 0.0 },
            0.0,
        ],
        forward: four(vw.forward, 0.0),
        debug: [viewer.mode as u32 as f32, near, far, ppp.max(1.0)],
        right: four(vw.right, vw.focal),
        up: four(vw.up, if viewer.camera.ortho { vw.dist } else { 0.0 }),
        env: viewer.environment.as_ref().map_or([0.0; 4], |e| {
            [e.turn, e.strength, if e.backdrop { 1.0 } else { 0.0 }, 1.0]
        }),
    };
    let stage_view = StageView::new(&vw, frame.view_proj, viewer.camera.ortho, (near, far), size);
    let bias = ((widest * 0.5 + 1.0) * 100.0).round() as i32;
    if canvas.capacity < draws.len() as u64 {
        let capacity = (draws.len() as u64).next_power_of_two();
        let (buffer, group) = state.draw_buffer(capacity);
        canvas.draws = buffer;
        canvas.draw_group = group;
        canvas.capacity = capacity;
    }
    let device = state.device.clone();
    let queue = state.queue.clone();
    let mut encoder = device.create_command_encoder(&Default::default());
    if !viewer.rigs.is_empty() {
        let uploaded = state.scenes.get_mut(&scene.id).expect("uploaded");
        let gpu = (&device, &queue);
        state.deformer.prepare(
            gpu,
            &mut encoder,
            &viewer.rigs,
            (&uploaded.vertices, &uploaded.firsts),
            &mut uploaded.deformed,
            || gather(scene).into_iter().flat_map(|g| g.vertices).collect(),
        );
        if let Some(deformed) = &mut uploaded.deformed {
            state
                .deformer
                .run(gpu, &mut encoder, &viewer.rigs, &uploaded.firsts, deformed);
        }
    }
    let mut painted = Painted {
        hardware: state.tracer.as_ref().is_some_and(|t| t.hardware),
        ..Painted::default()
    };
    let mut present = None;
    if let Some(trace) = trace {
        let snapshot = Snapshot {
            scene: scene.id,
            camera: viewer.camera,
            looks: viewer.looks.to_vec(),
            cut: viewer.cut,
            style,
            trace,
            mode: viewer.mode,
            environment: viewer.environment.clone(),
        };
        if canvas.target.as_ref().is_none_or(|t| t.size() != size) {
            canvas.target = Some(Target::new(&device, size));
            canvas.last = None;
        }
        let target = canvas.target.as_mut().expect("made above");
        let offline = matches!(mode, Mode::Offline(_));
        let heat = viewer.mode == RenderMode::Traversal;
        let moved = canvas.last.as_ref() != Some(&snapshot);
        if moved {
            canvas.last = Some(snapshot);
            target.samples = 0;
            target.stamp = target.stamp.wrapping_add(1);
        }
        let tracer = state.tracer.as_ref().expect("tracing");
        let Uploaded {
            vertices,
            batches,
            traced,
            ..
        } = state.scenes.get_mut(&scene.id).expect("uploaded");
        let traced = traced.as_mut().expect("traced");
        let looks: Vec<Look> = batches.iter().map(|b| viewer.look(b.group)).collect();
        let sky_buffers = viewer
            .environment
            .as_ref()
            .and_then(|e| state.skies.get(&e.map.id()))
            .and_then(|s| s.traced.as_ref());
        let shot = Shot {
            view: &vw,
            ortho: viewer.camera.ortho,
            style: &style,
            cut: viewer.cut,
            trace,
            radius: scene.radius,
            heat,
            size,
            instances: looks.len() as u32,
            ambient: viewer.ambient(),
            backdrop: if heat {
                rgb(style.background).map(to_linear)
            } else {
                scene_colour(rgb(style.background))
            },
            sky: sky_buffers
                .zip(viewer.environment.as_ref())
                .map(|(b, e)| trace::Sky {
                    turn: e.turn,
                    strength: e.strength,
                    backdrop: e.backdrop,
                    size: b.size,
                }),
        };
        let frame_data = Frame {
            looks,
            style: &style,
            vertices,
            sky: sky_buffers,
        };
        if offline {
            while target.samples < trace.samples {
                let count = trace.per_frame.min(trace.samples - target.samples);
                let mut chunk = device.create_command_encoder(&Default::default());
                tracer.dispatch(
                    &device,
                    &queue,
                    &mut chunk,
                    traced,
                    &frame_data,
                    target,
                    &shot,
                    count,
                );
                queue.submit([chunk.finish()]);
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
            }
        } else if (heat || !moved) && target.samples < trace.samples {
            let count = trace.per_frame.min(trace.samples - target.samples);
            tracer.dispatch(
                &device,
                &queue,
                &mut encoder,
                traced,
                &frame_data,
                target,
                &shot,
                count,
            );
        }
        painted.target = trace.samples;
        if target.samples >= SETTLE.min(trace.samples) {
            painted.samples = target.samples;
            present = Some(tracer.present_group(&device, &queue, target, heat));
        }
    } else {
        canvas.target = None;
        canvas.last = None;
    }
    let uploaded = &state.scenes[&scene.id];
    let vertices = uploaded
        .deformed
        .as_ref()
        .filter(|_| !viewer.rigs.is_empty())
        .map_or(&uploaded.vertices, |d| &d.vertices);
    let mut order: Vec<usize> = (0..items.len())
        .filter(|i| !items[*i].see_through)
        .collect();
    let mut behind: Vec<usize> = (0..items.len()).filter(|i| items[*i].see_through).collect();
    behind.sort_by(|a, b| items[*b].distance.total_cmp(&items[*a].distance));
    order.extend(behind);
    if present.is_some() {
        order.retain(|i| matches!(items[*i].kind, Kind::Stroke(_)) || !items[*i].see_through);
    }
    let fill = |item: &Item| match (present.is_some(), viewer.mode, item.see_through) {
        (true, _, _) => Fill::DepthOnly,
        (_, RenderMode::Overdraw, _) => Fill::Additive,
        (_, _, true) => Fill::SeeThrough,
        _ if item.strands => Fill::Covered,
        _ => Fill::Opaque,
    };
    for item in &items {
        match item.kind {
            Kind::Batch(b) => {
                state
                    .pipelines
                    .surface(&device, uploaded.batches[b].shader, fill(item), bias);
                if fill(item) == Fill::Covered {
                    let shader = uploaded.batches[b].shader;
                    state.pipelines.surface(&device, shader, Fill::Fringe, bias);
                }
            }
            Kind::Stroke(_) => {
                state.pipelines.line(&device, item.see_through);
            }
        }
    }
    queue.write_buffer(&canvas.frame, 0, bytemuck::bytes_of(&frame));
    let mut packed = vec![0u8; draws.len() * STRIDE as usize];
    for (k, d) in draws.iter().enumerate() {
        let at = k * STRIDE as usize;
        packed[at..at + std::mem::size_of::<DrawUniform>()].copy_from_slice(bytemuck::bytes_of(d));
    }
    if !packed.is_empty() {
        queue.write_buffer(&canvas.draws, 0, &packed);
    }
    let raster = present.is_none();
    let effects = super::Effects {
        reflections: effects.reflections && raster,
        ..effects
    };
    let wants_depth = !untouched && stages.need_depth(&effects);
    let wants_surface = !untouched && stages.need_surface(&effects);
    let screened = (occluded || screening) && raster;
    let scattering = if raster { scattering } else { 0 };
    let wants_depth = wants_depth || scattering > 0;
    let layers = if raster { lights.len() } else { 0 };
    let light_matrices: Vec<[[f32; 4]; 4]> = lights.iter().map(|c| c.matrix).collect();
    if !untouched {
        let prepare = ScenePrepare {
            device: &device,
            queue: &queue,
            view: &stage_view,
            shadow_view_proj: &light_matrices,
        };
        for stage in &mut stages.scene {
            stage.prepare(&prepare);
        }
    }
    if let Some(texels) = shadow_size
        && layers
            > canvas
                .shadow
                .as_ref()
                .filter(|s| s.size == texels)
                .map_or(0, |s| s.layers.len())
    {
        canvas.shadow = Some(ShadowMap::new(&device, texels, layers as u32));
    }
    if (screened || wants_depth) && canvas.occlusion.is_none() {
        canvas.occlusion = Some(state.occlusion.targets(&device, size, DEPTH, &canvas.frame));
    }
    if scattering > 0
        && canvas.scatter.is_none()
        && let Some(screen) = &canvas.occlusion
    {
        let targets = state
            .scatter
            .targets(&device, size, &screen.depth, &canvas.frame);
        canvas.scatter = Some(targets);
    }
    if wants_surface && canvas.surface.is_none() {
        canvas.surface = Some(SurfaceBuffers::new(&device, size));
    }
    let shadow = canvas.shadow.as_ref().filter(|_| layers > 0);
    let occlusion = canvas.occlusion.as_ref().filter(|_| screened);
    let surface_depth = canvas
        .occlusion
        .as_ref()
        .filter(|_| screened || wants_depth)
        .map(|t| &t.depth);
    let shadow_layers = shadow
        .into_iter()
        .flat_map(|map| map.layers.iter().take(layers).enumerate());
    let depth_only = shadow_layers
        .map(|(i, view)| (DepthTarget::Shadow(i), view))
        .chain(surface_depth.map(|view| (DepthTarget::Surface, view)));
    for (target, view) in depth_only {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene3d depth"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &canvas.frame_group, &[]);
        pass.set_vertex_buffer(0, vertices.slice(..));
        for i in &solid {
            if let Kind::Batch(b) = items[*i].kind {
                let batch = &uploaded.batches[b];
                let set = &state.pipelines.shaders[batch.shader];
                let (pipeline, instance) = match target {
                    DepthTarget::Shadow(i) => (&set.shadow_depth, i as u32),
                    DepthTarget::Surface => (&set.surface_depth, 0),
                };
                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, &canvas.draw_group, &[(*i as u64 * STRIDE) as u32]);
                pass.set_bind_group(2, &batch.bind, &[]);
                pass.draw(
                    batch.first..batch.first + batch.count,
                    instance..instance + 1,
                );
            }
        }
        for stage in &stages.scene {
            stage.draw_depth(&mut pass, target);
        }
    }
    if let Some(targets) = occlusion {
        let map = shadow.map_or(&state.no_shadow, |map| &map.whole);
        state
            .occlusion
            .gather(&device, &mut encoder, targets, (map, &state.shadow_sampler));
    }
    let reflections = viewer
        .environment
        .as_ref()
        .and_then(|e| state.skies.get(&e.map.id()))
        .map_or(&state.ibl.blank, |sky| &sky.reflections);
    let light_with = |spread, depth| {
        bind(
        &device,
        &state.pipelines.light_layout,
        &[
                (6, wgpu::BindingResource::TextureView(spread)),
                (7, wgpu::BindingResource::TextureView(depth)),
            (0, wgpu::BindingResource::TextureView(reflections)),
            (1, wgpu::BindingResource::TextureView(&state.ibl.table)),
            (
                2,
                wgpu::BindingResource::TextureView(
                    shadow.map_or(&state.no_shadow, |map| &map.whole),
                ),
            ),
            (3, wgpu::BindingResource::Sampler(&state.shadow_sampler)),
            (
                4,
                wgpu::BindingResource::TextureView(occlusion.map_or(&state.white, |t| &t.smoothed)),
            ),
            (5, wgpu::BindingResource::Sampler(&state.ibl.sampler)),
        ],
    )
    };
    let unlit_group = light_with(&state.white, &state.no_depth);
    let scatter = canvas.scatter.as_ref().filter(|_| scattering > 0);
    let light_group = light_with(
        scatter.map_or(&state.white, |t| &t.spread),
        surface_depth.unwrap_or(&state.no_depth),
    );
    if let (Some(targets), Some(depth)) = (scatter, surface_depth) {
        {
            let mut pass = over_depth(&mut encoder, "scene3d skin light", &[&targets.light], depth);
            pass.set_bind_group(0, &canvas.frame_group, &[]);
            pass.set_bind_group(3, &unlit_group, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            for (i, b) in &skins {
                let batch = &uploaded.batches[*b];
                pass.set_pipeline(&state.pipelines.shaders[batch.shader].scatter);
                pass.set_bind_group(1, &canvas.draw_group, &[(*i as u64 * STRIDE) as u32]);
                pass.set_bind_group(2, &batch.bind, &[]);
                pass.draw(batch.first..batch.first + batch.count, 0..1);
            }
        }
        state
            .scatter
            .spread(&queue, &mut encoder, targets, scattering);
    }
    let surface = canvas.surface.as_ref().filter(|_| wants_surface);
    if let (Some(surface), Some(depth)) = (surface, surface_depth) {
        let targets = [
            &surface.normal_roughness,
            &surface.specular,
            &surface.mirrored,
        ];
        let mut pass = over_depth(&mut encoder, "scene3d surface buffers", &targets, depth);
        pass.set_bind_group(0, &canvas.frame_group, &[]);
        pass.set_bind_group(3, &unlit_group, &[]);
        pass.set_vertex_buffer(0, vertices.slice(..));
        for i in &solid {
            if let Kind::Batch(b) = items[*i].kind {
                let batch = &uploaded.batches[b];
                pass.set_pipeline(&state.pipelines.shaders[batch.shader].buffers);
                pass.set_bind_group(1, &canvas.draw_group, &[(*i as u64 * STRIDE) as u32]);
                pass.set_bind_group(2, &batch.bind, &[]);
                pass.draw(batch.first..batch.first + batch.count, 0..1);
            }
        }
    }
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &canvas.multisampled,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &canvas.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let (Some(group), Some(tracer)) = (&present, &state.tracer) {
            pass.set_pipeline(&tracer.present);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_bind_group(0, &canvas.frame_group, &[]);
        if present.is_none()
            && let Some(light) = viewer.environment.as_ref().filter(|e| e.backdrop)
            && let Some(sky) = state.skies.get(&light.map.id())
        {
            pass.set_pipeline(&state.pipelines.backdrop);
            pass.set_bind_group(1, &sky.group, &[]);
            pass.draw(0..3, 0..1);
        }
        let solid_count = order.iter().filter(|i| !items[**i].see_through).count();
        let (front, behind) = order.split_at(solid_count);
        let paint = |pass: &mut wgpu::RenderPass, i: usize, fill: Fill| {
            let item = &items[i];
            let offset = (i as u64 * STRIDE) as u32;
            pass.set_bind_group(1, &canvas.draw_group, &[offset]);
            match item.kind {
                Kind::Batch(b) => {
                    let batch = &uploaded.batches[b];
                    let key = (batch.shader, fill, bias);
                    pass.set_pipeline(&state.pipelines.surfaces[&key]);
                    pass.set_bind_group(2, &batch.bind, &[]);
                    pass.set_bind_group(3, &light_group, &[]);
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.draw(batch.first..batch.first + batch.count, 0..1);
                }
                Kind::Stroke(s) => {
                    let stroke = &uploaded.strokes[s];
                    pass.set_pipeline(&state.pipelines.lines[&item.see_through]);
                    pass.set_vertex_buffer(0, stroke.segments.slice(..));
                    pass.draw(0..6, 0..stroke.count);
                }
            }
        };
        for i in front {
            paint(&mut pass, *i, fill(&items[*i]));
        }
        if !untouched {
            for stage in &stages.scene {
                stage.draw(&mut pass);
            }
            pass.set_bind_group(0, &canvas.frame_group, &[]);
        }
        for i in front {
            if fill(&items[*i]) == Fill::Covered {
                paint(&mut pass, *i, Fill::Fringe);
            }
        }
        for i in behind {
            paint(&mut pass, *i, fill(&items[*i]));
        }
    }
    let finish = Composite {
        background: rgb(style.background),
        untouched,
        effects,
        view: &stage_view,
        depth: surface_depth.filter(|_| wants_depth),
        surface,
    };
    let shown = canvas.large.as_ref().filter(|_| each > 1).unwrap_or(output);
    state.post.finish(
        (&device, &queue),
        &mut encoder,
        &mut canvas.post,
        stages,
        &finish,
        shown,
    );
    if each > 1 {
        let gpu = (&device, &queue);
        state.post.average(gpu, &mut encoder, shown, output, each);
    }
    queue.submit([encoder.finish()]);
    painted
}

fn over_depth<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    label: &str,
    colours: &[&wgpu::TextureView],
    depth: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    let attachments: Vec<_> = colours
        .iter()
        .map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        })
        .collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &attachments,
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

const HEAT: Trace = Trace {
    samples: 4,
    bounces: 1,
    per_frame: 4,
};

fn pass_for<M: Material>(viewer: &Viewer<M>) -> Option<Trace> {
    match viewer.mode {
        RenderMode::Traversal => Some(HEAT),
        RenderMode::Shaded => viewer.trace,
        _ => None,
    }
}

fn read_back(state: &State, target: &wgpu::Texture, [w, h]: [u32; 2]) -> Vec<u8> {
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = state.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scene3d read back"),
        size: row as u64 * h as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = state.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    state.queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = state.device.poll(wgpu::PollType::wait_indefinitely());
    let data = slice.get_mapped_range().expect("readback buffer is mapped");
    let pixels = (0..h as usize)
        .flat_map(|y| data[y * row as usize..][..w as usize * 4].to_vec())
        .collect();
    drop(data);
    buffer.unmap();
    pixels
}
