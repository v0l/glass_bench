use super::area::{self, AreaLight, Cone};
use super::blend_order::{self, Eye, MOST_SORTED, Sorted, Step};
use super::blocks::{self, Packed, SceneTexture, packed};
use super::cull::{
    Culling, Drawn, Seen, Shown, Span, When, before_eye, front_to_back, grown, hull, joined,
    nearest, occluders, on_screen, prepass_pays, seen, worth_asking,
};
use super::deform::{DeformRoute, Deformed, Deformer};
use super::finish::{Finish, pores, strand_flow};
use super::fog::Fog;
use super::fringe::{Fringe, FringeTargets, LAID, gathering};
use super::hidden::{Asked, Hidden};
use super::ibl::{Ibl, SMOOTHEST_LEVEL};
use super::levels::{self, Fit, Fitting, MemberFit, RigsAt};
use super::live::LiveImages;
use super::local;
use super::maps::{tangents, uv_density};
use super::mips::{Shrink, mip_levels, treatment};
use super::pass::{
    COMMON, HDR, PassTiming, Shape, attachment, bind, drawn_window, module, texture, uniform_buffer,
};
use super::point_light::PointLight;
use super::post::{Composite, Post, Targets, scene_colour};
use super::recorder::{Bound, DrawTable, Paging, Recorder};
use super::rig::widest;
use super::scatter::{Scatter, ScatterTargets, taps};
use super::shade::{
    AreaScreens, Cascade, MOST_SHADOWS, Occlusion, OcclusionTargets, Sight, cascade_constants,
    cascades, sky_cascade, whole_cascade,
};
use super::stage::{DepthTarget, ScenePrepare, StageView, Stages, SurfaceBuffers};
use super::trace::{self, Frame, Piece, Shot, Target, Traced, Tracer};
use super::{
    Aabb, BatchKey, Camera, Cut, EMPTY, Environment, Image, Look, Material, Painted, Pbr,
    RenderMode, Scene, Style, Trace, V3, Vantage, View, Viewer, batch_key, batches, depth_range,
    dot, grow, palette, placed, point, rgb, sub, to_linear,
};
use bytemuck::{Pod, Zeroable};
use glasswork_gpu::{GpuTimer, PassTime};
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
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

pub const MISBOUND_GL: &str =
    "3D needs OpenGL 4.2 or newer here: wgpu binds shader resources wrongly on this context";

fn misbinds(adapter: &wgpu::Adapter) -> bool {
    let refused = glasswork_gpu::check_adapter(adapter);
    if let Err(error) = &refused {
        log::warn!("{MISBOUND_GL}: {error}");
    }
    refused.is_err()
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
const DRAW_BYTES: u64 = std::mem::size_of::<DrawUniform>() as u64;
const WORTH_MERGING: usize = 128;
const SETTLE: u32 = 16;
const PENUMBRA: f32 = 0.12;
const SKY_SHARE: u32 = 4;
const SKY_SPREAD: f32 = 0.43;
const STRAND_SOLID: f32 = 0.9;
const FITTED_AT_ONCE: u32 = 2048;
const AHEAD_BIAS: i32 = 256;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct FrameUniform {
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
    strands: [f32; 4],
    areas: [f32; 4],
    fog_colour: [f32; 4],
    fog_shape: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Segment {
    ends: [V3; 2],
    place: u32,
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
    lamps: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    colour: [f32; 3],
    pub uv: [f32; 2],
    place: u32,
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
    detail: wgpu::TextureView,
    live: Option<LiveBind>,
    explicit_colour: bool,
    explicit_material: bool,
    first: u32,
    count: u32,
    aabb: Aabb,
    members: Vec<Member>,
    double_sided: bool,
    cuts_holes: bool,
    shown: [Option<wgpu::TextureView>; 5],
}

struct LiveBind {
    views: [Option<wgpu::TextureView>; 5],
    decoded: [bool; 5],
    bind: wgpu::BindGroup,
}

impl Batch {
    fn maps(&self) -> [Option<usize>; 5] {
        [
            self.texture,
            self.normal_map,
            self.metal_rough_map,
            self.occlusion_map,
            self.emission_map,
        ]
    }

    fn joins(&self, next: &Batch) -> bool {
        let sorted = |b: &Batch| b.pbr.alpha == super::AlphaMode::Blend;
        self.shader == next.shader && self.bind == next.bind && !sorted(self) && !sorted(next)
    }

    fn material(&self) -> &wgpu::BindGroup {
        self.live.as_ref().map_or(&self.bind, |l| &l.bind)
    }

    fn decoded(&self, map: usize) -> bool {
        self.live.as_ref().is_some_and(|l| l.decoded[map])
    }
}

struct Member {
    surface: usize,
    aabb: Aabb,
    corners: std::ops::Range<u32>,
}

struct Fitted {
    key: Vec<(u64, usize)>,
    indices: wgpu::Buffer,
    corners: Vec<u32>,
    reached: Vec<bool>,
    batches: Vec<Vec<MemberFit>>,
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
    fitting: Fitting,
    fitted: Option<Fitted>,
    merges: bool,
    textures: Vec<SceneTexture>,
}

#[derive(Clone, PartialEq)]
struct Snapshot {
    scene: u64,
    camera: Camera,
    vantage: Option<Vantage>,
    looks: Vec<Look>,
    cut: Option<Cut>,
    style: Style,
    trace: Trace,
    mode: RenderMode,
    environment: Option<super::EnvironmentLight>,
    areas: Vec<AreaLight>,
    fog: Option<Fog>,
}

struct AreaTable {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl AreaTable {
    fn new(device: &wgpu::Device, lights: u32) -> AreaTable {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let shape = Shape::flat([area::TEXELS, lights], wgpu::TextureFormat::Rgba32Float);
        let texture = texture(device, "scene3d area lights", shape, usage);
        AreaTable {
            view: texture.create_view(&Default::default()),
            texture,
        }
    }

    fn write(&self, queue: &wgpu::Queue, rows: &[[[f32; 4]; area::TEXELS as usize]]) {
        queue.write_texture(
            self.texture.as_image_copy(),
            bytemuck::cast_slice(rows),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(std::mem::size_of_val(&rows[0]) as u32),
                rows_per_image: None,
            },
            self.texture.size(),
        );
    }
}

type Sharpness<'a> = Box<dyn Fn(&[V3; 8]) -> f32 + 'a>;

struct FrameBinding {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl FrameBinding {
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> FrameBinding {
        let buffer = uniform_buffer(device, std::mem::size_of::<FrameUniform>() as u64);
        let group = bind(device, layout, &[(0, buffer.as_entire_binding())]);
        FrameBinding { buffer, group }
    }
}

struct Canvas {
    size: [u32; 2],
    large: Option<wgpu::TextureView>,
    multisampled: wgpu::TextureView,
    resolved: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    post: Targets,
    shadow: Option<ShadowMap>,
    sky_shadow: Option<ShadowMap>,
    surface: Option<SurfaceBuffers>,
    occlusion: Option<OcclusionTargets>,
    veil: Option<wgpu::TextureView>,
    scatter: Option<ScatterTargets>,
    fringe: Option<FringeTargets>,
    areas: Option<AreaTable>,
    area_screens: Option<AreaScreens>,
    area_frames: Vec<FrameBinding>,
    frame: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    draws: DrawTable,
    target: Option<Target>,
    last: Option<Snapshot>,
    asked: Option<Asked>,
    sorted: Sorted,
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
    fn new(device: &wgpu::Device, size: u32, layers: u32, gl: bool) -> ShadowMap {
        let shape = Shape {
            layers: if gl { layers.max(2) } else { layers },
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cover {
    Textured,
    Solid,
    OneSided,
}

struct ShaderSet {
    module: wgpu::ShaderModule,
    surface_depth: [wgpu::RenderPipeline; 3],
    shadow_depth: [wgpu::RenderPipeline; 3],
    buffers: wgpu::RenderPipeline,
    scatter: wgpu::RenderPipeline,
    veil: wgpu::RenderPipeline,
}

impl ShaderSet {
    fn new(
        device: &wgpu::Device,
        bare_layout: &wgpu::PipelineLayout,
        surface_layout: &wgpu::PipelineLayout,
        (material, build): (&str, Build),
    ) -> ShaderSet {
        let levels = format!(
            "const SMOOTHEST_LEVEL: f32 = {SMOOTHEST_LEVEL:.1};\nconst SCENE_SAMPLES: u32 = {SAMPLES}u;\nconst DRAWS_A_PAGE: u32 = {}u;\nconst PANELS_SHINE: bool = {};\nconst SKY_SHADOWED: bool = {};",
            build.paging.draws, build.panels, build.sky
        );
        let parts = [
            COMMON,
            &levels,
            &cascade_constants(),
            include_str!("frame.wgsl"),
            include_str!("shader.wgsl"),
            include_str!("shadow.wgsl"),
            include_str!("finish.wgsl"),
            area::SHARED,
            include_str!("area_shadow.wgsl"),
            include_str!("area.wgsl"),
            local::SHARED,
            include_str!("backdrop.wgsl"),
            material,
        ];
        let module = module(device, "scene3d", &parts);
        let depth = |vertex, textured| {
            [Cover::Textured, Cover::Solid, Cover::OneSided].map(|cover| {
                let (layout, fragment) = match cover {
                    Cover::Textured => (surface_layout, Some(textured)),
                    Cover::Solid | Cover::OneSided => (bare_layout, None),
                };
                let one_sided = cover == Cover::OneSided;
                single_sample(device, layout, &module, (vertex, fragment), &[], one_sided)
            })
        };
        let lit = |fragment, colours| {
            let entries = ("surface_vertex", Some(fragment));
            let targets = vec![HDR.into(); colours];
            single_sample(device, surface_layout, &module, entries, &targets, false)
        };
        let veil = wgpu::ColorTargetState {
            blend: Some(wgpu::BlendState {
                color: LAID,
                alpha: LAID,
            }),
            ..HDR.into()
        };
        let veiling = ("surface_vertex", Some("veil_fragment"));
        ShaderSet {
            surface_depth: depth("surface_vertex", "depth_fragment"),
            shadow_depth: depth("shadow_vertex", "shadow_fragment"),
            buffers: lit("buffers_fragment", 3),
            scatter: lit("scatter_fragment", 1),
            veil: single_sample(device, surface_layout, &module, veiling, &[veil], false),
            module,
        }
    }
}

struct Pipelines {
    cutout: bool,
    frame_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    sky_layout: wgpu::BindGroupLayout,
    light_layout: wgpu::BindGroupLayout,
    backdrop: wgpu::RenderPipeline,
    haze: wgpu::RenderPipeline,
    surface_layout: wgpu::PipelineLayout,
    line_layout: wgpu::PipelineLayout,
    pagings: [Paging; 2],
    built: Built,
    spare: Vec<Built>,
}

#[derive(Clone, Copy, PartialEq)]
struct Build {
    paging: Paging,
    panels: bool,
    sky: bool,
}

struct Built {
    build: Build,
    shaders: HashMap<&'static str, ShaderSet>,
    surfaces: HashMap<(&'static str, Fill, i32, bool), wgpu::RenderPipeline>,
    lines: HashMap<bool, wgpu::RenderPipeline>,
}

impl Built {
    fn new(build: Build) -> Built {
        Built {
            build,
            shaders: HashMap::new(),
            surfaces: HashMap::new(),
            lines: HashMap::new(),
        }
    }
}

struct State {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipelines: Pipelines,
    ibl: Ibl,
    post: Post,
    occlusion: Occlusion,
    scatter: Scatter,
    fringe: Fringe,
    pores: wgpu::TextureView,
    clear: wgpu::TextureView,
    shadow_sampler: wgpu::Sampler,
    no_shadow: wgpu::TextureView,
    no_areas: wgpu::TextureView,
    resolved: bool,
    refusal: Option<&'static str>,
    no_depth: wgpu::TextureView,
    tracer: Option<Tracer>,
    sampler: wgpu::Sampler,
    white: wgpu::TextureView,
    flat: wgpu::TextureView,
    scenes: HashMap<u64, Uploaded>,
    skies: HashMap<u64, Sky>,
    uploads: u64,
    block_features: wgpu::Features,
    deformer: Deformer,
    hidden: Hidden,
    tiled: bool,
    mark: Option<PassMark>,
    timer: Option<GpuTimer>,
}

pub type PassMark = Arc<dyn Fn(&mut wgpu::CommandEncoder, &'static str) + Send + Sync>;

pub struct Renderer3d {
    stages: Stages,
    state: State,
    canvas: Option<Canvas>,
    drawn: Drawn,
}

impl Renderer3d {
    pub fn new(adapter: &wgpu::Adapter, device: &wgpu::Device, queue: &wgpu::Queue) -> Renderer3d {
        let anisotropic = adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::ANISOTROPIC_FILTERING);
        let resolved = adapter.get_info().backend == wgpu::Backend::Gl;
        let pipelines = Pipelines::new(device, resolved);
        let per_sample = !resolved
            && adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::MULTISAMPLED_SHADING);
        let refusal = misbinds(adapter).then_some(MISBOUND_GL);
        let tracer =
            (refusal.is_none() && trace::supported(device, adapter)).then(|| Tracer::new(device));
        let white = image_view(
            device,
            queue,
            &Image {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            },
            Shrink::Plain,
        );
        let flat = image_view(
            device,
            queue,
            &Image {
                width: 1,
                height: 1,
                rgba: vec![128, 128, 255, 255],
            },
            Shrink::Plain,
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
        let no_shadow = ShadowMap::new(device, 1, 1, resolved).whole;
        Renderer3d {
            stages: Stages::standard(device),
            state: State {
                device: device.clone(),
                queue: queue.clone(),
                pipelines,
                ibl: Ibl::new(device, queue),
                post: Post::new(device, resolved),
                resolved,
                occlusion: Occlusion::new(device),
                scatter: Scatter::new(device),
                fringe: Fringe::new(device, per_sample),
                pores: image_view(device, queue, &pores(), Shrink::Plain),
                clear: image_view(
                    device,
                    queue,
                    &Image {
                        width: 1,
                        height: 1,
                        rgba: vec![0; 4],
                    },
                    Shrink::Plain,
                ),
                shadow_sampler,
                no_shadow,
                no_areas: attachment(
                    device,
                    "scene3d no areas",
                    Shape {
                        layers: 2,
                        ..Shape::flat([1, 1], HDR)
                    },
                )
                .create_view(&Default::default()),
                no_depth: attachment(device, "scene3d no depth", Shape::flat([1, 1], DEPTH))
                    .create_view(&Default::default()),
                tracer,
                sampler,
                white,
                flat,
                scenes: HashMap::new(),
                skies: HashMap::new(),
                uploads: 0,
                block_features: blocks::sampled_in_hardware(device),
                deformer: Deformer::new(adapter),
                hidden: Hidden::new(adapter, device),
                tiled: adapter.get_info().transient_saves_memory == Some(true),
                mark: None,
                timer: None,
                refusal,
            },
            canvas: None,
            drawn: Drawn::default(),
        }
    }

    pub fn stages_mut(&mut self) -> &mut Stages {
        &mut self.stages
    }

    pub fn mark_passes(&mut self, mark: Option<PassMark>) {
        self.state.mark = mark;
    }

    pub fn set_pass_profiling(&mut self, on: bool) {
        self.state.timer = on
            .then(|| GpuTimer::when_supported(&self.state.device, &self.state.queue))
            .flatten();
    }

    pub fn pass_profiling(&self) -> bool {
        self.state.timer.is_some()
    }

    pub fn pass_times(&self) -> Vec<PassTime> {
        let timer = self.state.timer.as_ref();
        timer.map_or_else(Vec::new, |timer| timer.read(&self.state.device))
    }

    pub fn unsupported(&self) -> Option<&'static str> {
        self.state.refusal
    }

    pub fn tiled(&self) -> bool {
        self.state.tiled
    }

    #[cfg(test)]
    pub(crate) fn shades_sky(&self) -> bool {
        self.state.pipelines.built.build.sky
    }

    #[cfg(test)]
    pub(crate) fn shades_panels(&self) -> bool {
        self.state.pipelines.built.build.panels
    }

    #[cfg(test)]
    pub(crate) fn assume_tiled(&mut self, tiled: bool) {
        self.state.tiled = tiled;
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

    pub fn last_drawn(&self) -> Drawn {
        self.drawn
    }

    pub fn occluded_batches(&self) -> Option<u32> {
        let asked = self.canvas.as_ref()?.asked.as_ref()?;
        Some(asked.hidden(&self.state.device, &self.state.queue))
    }

    pub fn uploads(&self) -> u64 {
        self.state.uploads
    }

    pub fn limit_block_textures(&mut self, allowed: wgpu::Features) {
        self.state.block_features = self.state.device.features() & allowed;
        self.state.scenes.clear();
    }

    pub fn textures(&self) -> impl Iterator<Item = &SceneTexture> {
        self.state.scenes.values().flat_map(|s| &s.textures)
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
        self.run(viewer, target, size, (mode, false))
    }

    pub fn render_rgba<M: Material>(
        &mut self,
        viewer: &Viewer<M>,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, &'static str> {
        if let Some(error) = self.unsupported() {
            return Err(error);
        }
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
        let view = target.create_view(&Default::default());
        self.run(viewer, &view, size, (mode, true))?;
        Ok(read_back(&self.state, &target, size))
    }

    fn run<M: Material>(
        &mut self,
        viewer: &Viewer<M>,
        target: &wgpu::TextureView,
        size: [u32; 2],
        (mode, wait): (Mode, bool),
    ) -> Result<Painted, &'static str> {
        if let Some(timer) = &self.state.timer {
            timer.begin_frame();
        }
        let refused = self
            .unsupported()
            .or_else(|| viewer.unsupported())
            .or_else(|| {
                let features = self.state.device.features();
                super::live::refusal(&viewer.scene, &viewer.live, features)
            });
        if let Some(error) = refused {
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
                (mode, wait),
            )
        });
        self.drawn = painted.map(|p| p.drawn).unwrap_or_default();
        if painted.is_err() {
            if let Some(timer) = &self.state.timer {
                timer.begin_frame();
            }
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
    fn new(device: &wgpu::Device, cutout: bool) -> Pipelines {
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
                    wgpu::TextureSampleType::Float { filterable: false },
                    wgpu::TextureViewDimension::D2,
                ),
                view_entry(
                    8,
                    wgpu::TextureSampleType::Float { filterable: false },
                    wgpu::TextureViewDimension::D2Array,
                ),
                texture_entry(9, false),
                view_entry(
                    10,
                    wgpu::TextureSampleType::Float { filterable: false },
                    wgpu::TextureViewDimension::D2Array,
                ),
                view_entry(
                    11,
                    wgpu::TextureSampleType::Float { filterable: false },
                    wgpu::TextureViewDimension::D2Array,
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
        let line_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene3d lines"),
            bind_group_layouts: &[Some(&frame_layout), Some(&draw_layout)],
            immediate_size: 0,
        });
        let limits = device.limits();
        let pagings = [
            Paging::alone(&limits, DRAW_BYTES),
            Paging::merged(&limits, DRAW_BYTES),
        ];
        let mut built = Built::new(Build {
            paging: pagings[0],
            panels: false,
            sky: false,
        });
        let look = (PLAIN, built.build);
        let plain = ShaderSet::new(device, &line_layout, &surface_layout, look);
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
        let haze_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene3d haze"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let haze = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene3d haze"),
            layout: Some(&haze_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("fullscreen_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("haze_fragment"),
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
        built.shaders.insert(PLAIN, plain);
        Pipelines {
            cutout,
            frame_layout,
            draw_layout,
            texture_layout,
            sky_layout,
            light_layout,
            backdrop,
            haze,
            surface_layout,
            line_layout,
            pagings,
            built,
            spare: Vec::new(),
        }
    }

    fn choose(&mut self, merged: bool, panels: bool, sky: bool) {
        let paging = self.pagings[usize::from(merged)];
        let build = Build {
            paging,
            panels,
            sky,
        };
        if self.built.build == build {
            return;
        }
        let kept = self.spare.iter().position(|b| b.build == build);
        let next = kept.map_or_else(|| Built::new(build), |i| self.spare.swap_remove(i));
        self.spare.push(std::mem::replace(&mut self.built, next));
    }

    fn set(&mut self, device: &wgpu::Device, shader: &'static str) -> &ShaderSet {
        let look = (shader, self.built.build);
        self.built.shaders.entry(shader).or_insert_with(|| {
            ShaderSet::new(device, &self.line_layout, &self.surface_layout, look)
        })
    }

    fn surface(
        &mut self,
        device: &wgpu::Device,
        shader: &'static str,
        (fill, one_sided): (Fill, bool),
        bias: i32,
    ) {
        self.set(device, shader);
        let set = &self.built.shaders[shader];
        let layout = match fill {
            Fill::Ahead => &self.line_layout,
            _ => &self.surface_layout,
        };
        self.built
            .surfaces
            .entry((shader, fill, bias, one_sided))
            .or_insert_with(|| {
                pipeline(
                    device,
                    layout,
                    &set.module,
                    ("surface_vertex", fill.fragment(self.cutout)),
                    VERTICES,
                    (fill, one_sided),
                    wgpu::DepthBiasState {
                        constant: if fill == Fill::Ahead { AHEAD_BIAS } else { 1 },
                        slope_scale: bias as f32 / 100.0,
                        clamp: 0.0,
                    },
                )
            });
    }

    fn line(&mut self, device: &wgpu::Device, see_through: bool) -> &wgpu::RenderPipeline {
        self.set(device, PLAIN);
        let (layout, module) = (&self.line_layout, &self.built.shaders[PLAIN].module);
        self.built.lines.entry(see_through).or_insert_with(|| {
            let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Uint32];
            pipeline(
                device,
                layout,
                module,
                ("line_vertex", Some("line_fragment")),
                wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Segment>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                },
                if see_through {
                    (Fill::SeeThrough, false)
                } else {
                    (Fill::Opaque, false)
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
        attribute(5, wgpu::VertexFormat::Uint32, 44),
    ],
};

fn single_sample(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    (vertex, fragment): (&str, Option<&str>),
    colours: &[wgpu::ColorTargetState],
    one_sided: bool,
) -> wgpu::RenderPipeline {
    let targets: Vec<_> = colours.iter().cloned().map(Some).collect();
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vertex),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers: &[Some(VERTICES)],
        },
        fragment: fragment.map(|entry| wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: one_sided.then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(colours.iter().all(|c| c.blend.is_none())),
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
    Settled,
    Fringe,
    Ahead,
    AheadStrands,
}

impl Fill {
    fn fragment(self, cutout: bool) -> Option<&'static str> {
        match self {
            Fill::Covered | Fill::Settled if cutout => Some("cutout_fragment"),
            Fill::AheadStrands if cutout => Some("cutout_ahead_fragment"),
            Fill::Covered | Fill::Settled => Some("coverage_fragment"),
            Fill::Fringe if cutout => Some("cutout_fringe_fragment"),
            Fill::Fringe => Some("fringe_fragment"),
            Fill::Ahead => None,
            Fill::AheadStrands => Some("coverage_ahead_fragment"),
            _ => Some("surface_fragment"),
        }
    }

    fn ahead(self) -> bool {
        matches!(self, Fill::Ahead | Fill::AheadStrands)
    }
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    (vertex, fragment): (&str, Option<&str>),
    buffer: wgpu::VertexBufferLayout,
    (fill, one_sided): (Fill, bool),
    bias: wgpu::DepthBiasState,
) -> wgpu::RenderPipeline {
    let keep = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let blend = match fill {
        Fill::SeeThrough => Some(wgpu::BlendState {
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
        _ => None,
    };
    let write_mask = match fill {
        Fill::DepthOnly => wgpu::ColorWrites::empty(),
        _ => wgpu::ColorWrites::ALL,
    };
    let (depth_write, depth_compare) = match fill {
        Fill::SeeThrough | Fill::Fringe => (false, wgpu::CompareFunction::Less),
        Fill::Settled => (false, wgpu::CompareFunction::Equal),
        Fill::Covered => (true, wgpu::CompareFunction::LessEqual),
        Fill::Additive => (false, wgpu::CompareFunction::Always),
        _ => (true, wgpu::CompareFunction::Less),
    };
    let targets = [Some(wgpu::ColorTargetState {
        format: HDR,
        blend,
        write_mask,
    })];
    let targets: &[_] = match fill {
        Fill::Fringe => &gathering(),
        _ if fill.ahead() => &[],
        _ => &targets,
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
        fragment: fragment.map(|entry| wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets,
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode: one_sided.then_some(wgpu::Face::Back),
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

fn packed_image(image: &Image, shrink: Shrink, features: wgpu::Features) -> Packed {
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
    packed(&mip_levels(image, shrink), features, shrink)
}

fn image_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &Image,
    shrink: Shrink,
) -> wgpu::TextureView {
    let packed = packed_image(image, shrink, wgpu::Features::empty());
    blocks::upload(device, queue, "scene3d image", &packed)
}

fn material_group<'a>(
    state: &'a State,
    maps: [Option<&'a wgpu::TextureView>; 5],
    explicit_lod: Option<u32>,
    detail: &'a wgpu::TextureView,
) -> wgpu::BindGroup {
    let view = |m: Option<&'a wgpu::TextureView>, blank: &'a wgpu::TextureView| m.unwrap_or(blank);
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

pub(super) struct Gathered<M> {
    key: BatchKey<M>,
    pub vertices: Vec<Vertex>,
    aabb: Aabb,
    pub members: Vec<(usize, usize, Aabb)>,
}

pub(super) fn gather<M: Material>(scene: &Scene<M>) -> Vec<Gathered<M>> {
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
                normal: s.normals.get(i).copied().unwrap_or(scene.up.axis()),
                colour: if painted {
                    linear(s.colours[i])
                } else {
                    colour
                },
                uv: s.uvs.get(i).copied().unwrap_or_default(),
                place: id as u32,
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
    let mut views: HashMap<(usize, Shrink), wgpu::TextureView> = HashMap::new();
    let mut textures = Vec::new();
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
    let mut groups = HashMap::new();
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
        let explicit = maps.map(|i| i.and_then(|i| scene.explicit_images.get(&i)));
        let lod = explicit.iter().any(Option::is_some).then(|| {
            super::explicit_image::explicit_material_lod_with_extras(explicit)
                .expect("validated material")
        });
        let flow = texture
            .filter(|_| material.finish().is_hair())
            .and_then(|i| Some((i, scene.images.get(i)?)))
            .map(|(i, image)| {
                let made = || image_view(device, &state.queue, &strand_flow(image), Shrink::Plain);
                flows.entry(i).or_insert_with(made).clone()
            });
        let detail = match (&flow, material.finish()) {
            (Some(flow), _) => flow,
            (None, Finish::Skin { .. }) => &state.pores,
            _ => &state.clear,
        };
        let colour_shrink = Shrink::colour(material.pbr());
        let shown: [Option<wgpu::TextureView>; 5] = std::array::from_fn(|slot| {
            let index = maps[slot]?;
            let image = scene.images.get(index)?;
            let explicit = scene.explicit_images.get(&index);
            let shrink = treatment(slot, explicit.is_some(), colour_shrink);
            let made = || {
                let (label, packed) = match explicit {
                    Some(explicit) => (
                        "explicit image levels",
                        explicit.packed(state.block_features),
                    ),
                    None => (
                        "scene3d image",
                        packed_image(image, shrink, state.block_features),
                    ),
                };
                let view = blocks::upload(device, &state.queue, label, &packed);
                textures.push(packed.about);
                view
            };
            Some(views.entry((index, shrink)).or_insert_with(made).clone())
        });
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
            bind: groups
                .entry((
                    maps,
                    colour_shrink,
                    lod,
                    material.finish().is_hair(),
                    material.finish().is_skin(),
                ))
                .or_insert_with(|| {
                    material_group(state, shown.each_ref().map(Option::as_ref), lod, detail)
                })
                .clone(),
            shown,
            detail: detail.clone(),
            live: None,
            explicit_colour: texture.is_some_and(|i| scene.explicit_images.contains_key(&i)),
            explicit_material: maps
                .iter()
                .flatten()
                .any(|i| scene.explicit_images.contains_key(i)),
            first: all.len() as u32,
            count: g.vertices.len() as u32,
            aabb: g.aabb,
            members: {
                let ends = g.members.iter().skip(1).map(|(_, start, _)| *start);
                let ends = ends.chain([g.vertices.len()]);
                let at = |corner: usize| (all.len() + corner) as u32;
                g.members
                    .iter()
                    .zip(ends)
                    .map(|((surface, start, own), end)| Member {
                        surface: *surface,
                        aabb: *own,
                        corners: at(*start)..at(end),
                    })
                    .collect()
            },
            double_sided: material.double_sided(),
            cuts_holes: material.shader().is_some_and(|s| s.contains("discard")),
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
        .enumerate()
        .map(|(i, l)| {
            let mut aabb = EMPTY;
            for [a, b] in &l.segments {
                grow(&mut aabb, *a);
                grow(&mut aabb, *b);
            }
            let place = (batches.len() + i) as u32;
            let segments: Vec<Segment> = l
                .segments
                .iter()
                .map(|ends| Segment { ends: *ends, place })
                .collect();
            Stroke {
                group: l.group,
                colour: l.colour,
                width: l.width,
                tinted: l.material.shading().tinted,
                count: l.segments.len() as u32,
                segments: vertex_buffer(state, "scene3d lines", bytemuck::cast_slice(&segments)),
                aabb,
            }
        })
        .collect();
    let joined = batches.windows(2).filter(|b: &&[Batch]| b[0].joins(&b[1]));
    Uploaded {
        merges: joined.count() >= WORTH_MERGING,
        owner: Arc::downgrade(&held),
        vertices,
        batches,
        strokes,
        traced: None,
        firsts,
        deformed: None,
        fitting: Fitting::default(),
        fitted: None,
        textures,
    }
}

fn install(state: &State, fit: Fit, vertices: usize) -> Option<Fitted> {
    let bytes: &[u8] = bytemuck::cast_slice(&fit.indices);
    let most = state.device.limits().max_buffer_size;
    if bytes.len() as u64 > most {
        log::warn!(
            "scene3d: mesh levels need {} bytes, over this GPU's {most} byte buffer limit",
            bytes.len()
        );
        return None;
    }
    let usage = wgpu::BufferUsages::INDEX;
    let mut reached = Vec::new();
    if !fit.key.is_empty() {
        reached.resize(vertices, false);
        for index in &fit.indices {
            if let Some(reached) = reached.get_mut(*index as usize) {
                *reached = true;
            }
        }
    }
    let (device, queue) = (&state.device, &state.queue);
    Some(Fitted {
        key: fit.key,
        indices: trace::buffer_with(device, queue, "scene3d levels", bytes, usage),
        corners: fit.indices,
        batches: fit.batches,
        reached,
    })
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
        let attachment_only = |label, format| {
            let shape = Shape {
                samples: SAMPLES,
                ..Shape::flat(size, format)
            };
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
            texture(&self.device, label, shape, usage).create_view(&Default::default())
        };
        let (multisampled, resolved) = if self.resolved {
            let single = attachment(&self.device, "scene3d resolved", Shape::flat(size, HDR));
            (
                attachment_only("scene3d multisampled", HDR),
                Some(single.create_view(&Default::default())),
            )
        } else {
            (view("scene3d multisampled", HDR), None)
        };
        let post = self.post.targets(
            &self.device,
            size,
            resolved.as_ref().unwrap_or(&multisampled),
        );
        let frame = FrameBinding::new(&self.device, &self.pipelines.frame_layout);
        let draws = self.draw_table(1);
        Canvas {
            size,
            large: None,
            post,
            multisampled,
            resolved,
            depth: attachment_only("scene3d depth", DEPTH),
            shadow: None,
            sky_shadow: None,
            surface: None,
            occlusion: None,
            veil: None,
            scatter: None,
            fringe: None,
            areas: None,
            area_screens: None,
            area_frames: Vec::new(),
            frame: frame.buffer,
            frame_group: frame.group,
            draws,
            target: None,
            last: None,
            asked: None,
            sorted: Sorted::default(),
        }
    }

    fn fit<M: Material>(&mut self, viewer: &Viewer<M>, wait: bool) {
        let rules = viewer.culling;
        if !(rules.back_faces || rules.shared_vertices || rules.levels) {
            return;
        }
        let id = viewer.scene.id;
        let rigs: RigsAt = viewer
            .rigs
            .iter()
            .map(|posed| (posed.rig.clone(), posed.first))
            .collect();
        let uploaded = self.scenes.get_mut(&id).expect("uploaded");
        let ready = |fitted: &Option<Fitted>| {
            let suits = |f: &Fitted| f.key == levels::key(&rigs);
            fitted.as_ref().is_some_and(suits)
        };
        if ready(&uploaded.fitted) && uploaded.fitting.idle() {
            return;
        }
        let mut fit = uploaded.fitting.finished(wait);
        let suits = |fit: &Fit| fit.key == levels::key(&rigs);
        if !ready(&uploaded.fitted) && !fit.as_ref().is_some_and(suits) && uploaded.fitting.idle() {
            let corners: u32 = uploaded.batches.iter().map(|b| b.count).sum();
            if wait || corners / 3 <= FITTED_AT_ONCE {
                fit = Some(levels::fit(&viewer.scene, &rigs));
            } else {
                uploaded.fitting = Fitting::start(&viewer.scene, rigs);
            }
        }
        if let Some(fit) = fit {
            let corners = uploaded.batches.iter().map(|b| b.count as usize).sum();
            let made = install(self, fit, corners);
            let uploaded = self.scenes.get_mut(&id).expect("uploaded");
            if made.is_none() {
                uploaded.fitting = Fitting::Failed;
            }
            uploaded.fitted = made;
        }
    }

    fn draw_table(&self, pages: u64) -> DrawTable {
        let paging = self.pipelines.built.build.paging;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d draws"),
            size: pages * paging.bytes,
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
                    size: wgpu::BufferSize::new(paging.draws * DRAW_BYTES),
                }),
            }],
        });
        DrawTable {
            buffer,
            group,
            pages,
            paging,
        }
    }

    fn bind_live(&mut self, scene: u64, live: &LiveImages) {
        let mut uploaded = self.scenes.remove(&scene).expect("uploaded");
        for batch in &mut uploaded.batches {
            let maps = batch.maps();
            let images = maps.map(|m| m.and_then(|i| live.get(&i)));
            if images.iter().all(Option::is_none) {
                batch.live = None;
                continue;
            }
            let views = images.map(|i| i.map(|i| i.view.clone()));
            let decoded = images.map(|i| i.is_some_and(|i| i.decoded_by_sampler()));
            if batch
                .live
                .as_ref()
                .is_some_and(|l| l.views == views && l.decoded == decoded)
            {
                continue;
            }
            let shown = std::array::from_fn(|i| views[i].as_ref().or(batch.shown[i].as_ref()));
            batch.live = Some(LiveBind {
                bind: material_group(self, shown, None, &batch.detail),
                views,
                decoded,
            });
        }
        self.scenes.insert(scene, uploaded);
    }

    fn prepare<M: Material>(&mut self, viewer: &Viewer<M>, traced: bool) {
        let scene = &viewer.scene;
        if !self.scenes.contains_key(&scene.id) {
            let uploaded = upload(self, scene);
            self.scenes.insert(scene.id, uploaded);
            self.uploads += 1;
        }
        self.bind_live(scene.id, &viewer.live);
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
            self.ibl.prefilter(
                &self.device,
                &self.queue,
                &view,
                w,
                PassTiming {
                    timer: self.timer.as_ref(),
                    label: "environment",
                },
            ),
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
    corners: [V3; 8],
    members: Vec<[V3; 8]>,
    cover: Cover,
    seen: bool,
    spans: Vec<Span>,
    question: Option<usize>,
}

impl Item {
    fn triangles(&self) -> u64 {
        self.spans.iter().map(Span::triangles).sum()
    }

    fn one_sided(&self) -> bool {
        self.cover == Cover::OneSided
    }

    fn ahead(&self) -> Option<Fill> {
        match (self.strands, self.cover) {
            (true, _) => Some(Fill::AheadStrands),
            (_, Cover::Textured) => None,
            _ => Some(Fill::Ahead),
        }
    }
}

struct Sieve<'a, M: Material> {
    viewer: &'a Viewer<M>,
    fitted: Option<&'a Fitted>,
    shared: bool,
    levels: bool,
    rig_scale: f32,
}

impl<M: Material> Sieve<'_, M> {
    fn spans(
        &self,
        (index, batch): (usize, &Batch),
        (corners, members): (&[V3; 8], &[[V3; 8]]),
        matrix: &[[f32; 4]; 4],
        pixels_per_unit: impl Fn(&[V3; 8]) -> f32,
        coarser: &mut u32,
    ) -> Vec<Span> {
        let frustum = self.viewer.culling.frustum;
        let whole = if frustum {
            seen(corners, matrix, [0.0; 2])
        } else {
            Seen::Whole
        };
        if whole == Seen::Outside {
            return Vec::new();
        }
        let look = self.viewer.look(batch.group);
        let fits = self.fitted.and_then(|f| f.batches.get(index));
        let fits = fits.filter(|_| self.shared);
        let levels = self.levels && fits.is_some();
        if whole == Seen::Whole && fits.is_none() {
            return vec![Span {
                indexed: false,
                range: batch.first..batch.first + batch.count,
            }];
        }
        let scale = widest(&glam::Mat3::from_mat4(glam::Mat4::from_cols_array(
            &look.placement,
        )));
        let mut spans = Vec::new();
        let mut chained: Vec<usize> = Vec::new();
        let mut kept: Vec<usize> = Vec::new();
        if levels {
            for chain in &self.viewer.scene.levels {
                let at = |surface: usize| {
                    batch
                        .members
                        .iter()
                        .position(|m| m.surface == surface)
                        .map(|i| (i, members.get(i).copied()))
                };
                chained.extend(
                    chain
                        .iter()
                        .flat_map(|cut| cut.surfaces.iter().copied())
                        .filter_map(|surface| at(surface).map(|(i, _)| i)),
                );
                let Some((_, Some(own))) = chain
                    .iter()
                    .flat_map(|cut| cut.surfaces.iter().copied())
                    .find_map(at)
                else {
                    continue;
                };
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for p in own {
                    for k in 0..3 {
                        lo[k] = lo[k].min(p[k]);
                        hi[k] = hi[k].max(p[k]);
                    }
                }
                let extent = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]]
                    .into_iter()
                    .fold(0.0f32, f32::max);
                let picked = levels::authored(chain, pixels_per_unit(&own) * scale * extent);
                if let Some(cut) = chain.get(picked) {
                    kept.extend(
                        cut.surfaces
                            .iter()
                            .copied()
                            .filter_map(|surface| at(surface).map(|(i, _)| i)),
                    );
                }
            }
        }
        for (i, (member, own)) in batch.members.iter().zip(members).enumerate() {
            if chained.contains(&i) && !kept.contains(&i) {
                continue;
            }
            if whole == Seen::Partly && seen(own, matrix, [0.0; 2]) == Seen::Outside {
                continue;
            }
            let fit = fits.and_then(|f| f.get(i));
            let next = match fit {
                Some(fit) if levels && !batch.finish.is_hair() => {
                    let rigged = self.rig_scale > 0.0;
                    let rigged = rigged && self.viewer.rig_part(member.surface).is_some();
                    let bent = if rigged { self.rig_scale } else { 1.0 };
                    fit.level(pixels_per_unit(own) * scale * bent)
                }
                _ => 0,
            };
            *coarser += (next > 0) as u32;
            joined(
                &mut spans,
                match fit {
                    Some(fit) => Span {
                        indexed: true,
                        range: fit.levels[next].range.clone(),
                    },
                    None => Span {
                        indexed: false,
                        range: member.corners.clone(),
                    },
                },
            );
        }
        spans
    }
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

fn blended_pieces<M: Material>(
    (viewer, uploaded): (&Viewer<M>, &Uploaded),
    (items, behind): (&[Item], &[usize]),
) -> Vec<blend_order::Piece> {
    let mut wanted: Vec<(usize, &Batch)> = behind
        .iter()
        .filter_map(|i| match items[*i].kind {
            Kind::Batch(b) => Some((*i, &uploaded.batches[b])),
            Kind::Stroke(_) => None,
        })
        .collect();
    wanted.sort_by_key(|(i, _)| items[*i].triangles());
    let mut room = MOST_SORTED;
    let mut pieces = Vec::new();
    for (item, batch) in wanted {
        let Some(left) = room.checked_sub(items[item].triangles() as usize) else {
            break;
        };
        room = left;
        let look = viewer.look(batch.group);
        let mut places: Vec<V3> = Vec::with_capacity(batch.count as usize);
        for member in &batch.members {
            let own = member.corners.len();
            match viewer.rig_part(member.surface) {
                Some((posed, part)) => {
                    places.extend(posed.bent(part).take(own).map(|b| look.place(b.position)));
                }
                None => {
                    let rest = &viewer.scene.surfaces[member.surface].positions[..own];
                    places.extend(rest.iter().map(|p| look.place(*p)));
                }
            }
        }
        for span in &items[item].spans {
            let corner = |at: u32| match uploaded.fitted.as_ref().filter(|_| span.indexed) {
                Some(fitted) => fitted.corners[at as usize],
                None => at,
            };
            pieces.extend(span.range.clone().step_by(3).map(|at| {
                let indices = [at, at + 1, at + 2].map(corner);
                blend_order::Piece {
                    item,
                    corners: indices.map(|i| places[(i - batch.first) as usize]),
                    indices,
                }
            }));
        }
    }
    pieces
}

fn posed_members<M: Material>(viewer: &Viewer<M>, batch: &Batch) -> Vec<Aabb> {
    let still = viewer.rigs.is_empty();
    let own = |m: &Member| match viewer.rig_part(m.surface).filter(|_| !still) {
        Some((posed, part)) => posed.bounds(part),
        None => m.aabb,
    };
    batch.members.iter().map(own).collect()
}

fn posed_bounds<M: Material>(viewer: &Viewer<M>, batch: &Batch, members: &[Aabb]) -> Aabb {
    if viewer.rigs.is_empty() {
        return batch.aabb;
    }
    let mut out = EMPTY;
    for own in members {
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
    (mode, wait): (Mode, bool),
) -> Painted {
    let ppp = viewer.line_scale * each as f32;
    let wants = !matches!(mode, Mode::Raster);
    state.prepare(viewer, wants);
    state.fit(viewer, wait);
    let panels: Vec<AreaLight> = viewer
        .area_lights
        .iter()
        .filter(|light| light.shines())
        .copied()
        .collect();
    let lamps: Vec<PointLight> = viewer
        .point_lights
        .iter()
        .filter(|light| light.shines())
        .take(local::most(&state.device, panels.len()))
        .copied()
        .collect();
    let merges = state.scenes[&viewer.scene.id].merges;
    let sky = matches!(mode, Mode::Raster) && viewer.effects.sky_shadows;
    state.pipelines.choose(merges, !panels.is_empty(), sky);
    let trace = tracing(state, viewer, &mode);
    let rules: Culling = viewer.culling;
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
        } else if let Some(colour) = look.tint {
            [
                to_linear(colour[0]),
                to_linear(colour[1]),
                to_linear(colour[2]),
                1.0,
            ]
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
            lamps: [0; 4],
            uv_transform: p.uv_transform,
            model: columns(&look.placement),
            normal: normal_matrix(&look.placement),
            tint,
            surface: [p.roughness, p.metallic, p.specular, flag(s.capped)],
            params: [
                opacity,
                if batch.explicit_colour || batch.decoded(0) {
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
                } else if batch.explicit_material || batch.decoded(4) {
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
                super::AlphaMode::Blend if strands => {
                    [2.0, p.base_alpha, STRAND_SOLID, STRAND_SOLID]
                }
                super::AlphaMode::Blend => [1.0, p.base_alpha, 0.0, 0.0],
                super::AlphaMode::Mask { cutoff } => [2.0, p.base_alpha, cutoff, 0.0],
            },
        });
        let members = posed_members(viewer, batch);
        let box_ = placed(&posed_bounds(viewer, batch, &members), &look);
        let members = members.iter().map(|own| placed(own, &look)).collect();
        let see_through = opacity < 1.0 || (p.alpha == super::AlphaMode::Blend && !strands);
        let solid = !see_through
            && viewer.cut.is_none()
            && p.alpha == super::AlphaMode::Opaque
            && !batch.cuts_holes;
        items.push(Item {
            kind: Kind::Batch(i),
            strands,
            see_through,
            distance: distance(&box_),
            corners: box_,
            members,
            cover: if solid { Cover::Solid } else { Cover::Textured },
            seen: true,
            spans: Vec::new(),
            question: None,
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
            coat: [0.0; 4],
            alpha: [0.0; 4],
            detail: [0.0; 4],
            lamps: [0; 4],
        });
        let box_ = placed(&stroke.aabb, &look);
        items.push(Item {
            kind: Kind::Stroke(i),
            strands: false,
            see_through: opacity < 1.0,
            distance: distance(&box_),
            corners: box_,
            members: Vec::new(),
            cover: Cover::Textured,
            seen: true,
            spans: Vec::new(),
            question: None,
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
    let (near, far) = match viewer.vantage {
        Some(vantage) => (vantage.near, vantage.far),
        None => depth_range(&corners, &vw, viewer.ortho()),
    };
    let view_proj = view_projection(&vw, size, viewer.ortho(), near, far);
    let rigs_mirrored = rules.back_faces && viewer.rigs.iter().any(|p| p.mirrored());
    let sieve = Sieve {
        viewer,
        fitted: uploaded.fitted.as_ref().filter(|f| {
            let at = viewer.rigs.iter().map(|p| (p.rig.id, p.first));
            at.eq(f.key.iter().copied())
        }),
        shared: (rules.shared_vertices || rules.levels)
            && !matches!(viewer.mode, RenderMode::Wireframe | RenderMode::Triangles),
        levels: rules.levels && viewer.mode == RenderMode::Shaded && trace.is_none(),
        rig_scale: viewer
            .rigs
            .iter()
            .map(|p| p.largest_scale())
            .fold(0.0, f32::max),
    };
    let shared = sieve.fitted.is_some() && sieve.shared;
    let mut drawn = Drawn::default();
    let mut rigs_needed = vec![false; viewer.rigs.len()];
    let mut need_rigs = |batch: &Batch| {
        for (needed, posed) in rigs_needed.iter_mut().zip(viewer.rigs.iter()) {
            let mut members = batch.members.iter();
            *needed = *needed || members.any(|m| posed.part_of(m.surface).is_some());
        }
    };
    let sees_backs = matches!(
        viewer.mode,
        RenderMode::Backfaces | RenderMode::Overdraw | RenderMode::Wireframe
    );
    for item in &mut items {
        match item.kind {
            Kind::Batch(b) => {
                let batch = &uploaded.batches[b];
                let near_pixels = |own: &[V3; 8]| {
                    let depth = if viewer.ortho() {
                        vw.dist
                    } else {
                        nearest(own, &vw).max(near)
                    };
                    vw.focal / depth
                };
                item.spans = sieve.spans(
                    (b, batch),
                    (&item.corners, &item.members),
                    &view_proj,
                    near_pixels,
                    &mut drawn.coarser,
                );
                item.seen = !item.spans.is_empty();
                let shown = item.triangles();
                drawn.triangles += shown;
                drawn.triangles_skipped += (batch.count as u64 / 3).saturating_sub(shown);
                if item.seen {
                    drawn.batches += 1;
                    need_rigs(batch);
                } else {
                    drawn.batches_skipped += 1;
                }
                let rigged = || {
                    let mut members = batch.members.iter();
                    members.any(|m| viewer.rig_part(m.surface).is_some())
                };
                let placement = glam::Mat4::from_cols_array(&viewer.look(batch.group).placement);
                if rules.back_faces
                    && item.cover == Cover::Solid
                    && !batch.double_sided
                    && !batch.finish.is_hair()
                    && !sees_backs
                    && glam::Mat3::from_mat4(placement).determinant() > 0.0
                    && !(rigs_mirrored && rigged())
                    && before_eye(&item.corners, &view_proj)
                    && let Some(fits) = sieve.fitted.and_then(|f| f.batches.get(b))
                    && fits.iter().all(|m| m.closed)
                {
                    item.cover = Cover::OneSided;
                    drawn.one_sided += 1;
                }
            }
            Kind::Stroke(_) => {
                let slack = size.map(|s| widest * 2.0 / s as f32);
                item.seen =
                    !rules.frustum || seen(&item.corners, &view_proj, slack) != Seen::Outside;
            }
        }
    }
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
    let shaded = key_lit || !panels.is_empty() || lamps.iter().any(|l| l.spot.is_some());
    let shadow_size = (realtime && effects.shadows && shaded).then(|| {
        effects
            .shadow_size
            .clamp(64, state.device.limits().max_texture_dimension_2d)
    });
    let occluded = realtime && effects.occlusion && effects.occlusion_radius > 0.0;
    let touching = realtime && key_lit && effects.contact_shadows > 0.0;
    let skins: Vec<(usize, usize)> = solid
        .iter()
        .filter_map(|i| match items[*i].kind {
            Kind::Batch(b) => {
                let skin = items[*i].seen && uploaded.batches[b].finish.is_skin();
                skin.then_some((*i, b))
            }
            Kind::Stroke(_) => None,
        })
        .collect();
    let scattering =
        if matches!(mode, Mode::Raster) && viewer.mode == RenderMode::Shaded && !skins.is_empty() {
            taps(effects.scatter)
        } else {
            0
        };
    let toward = lighting.direction_in(&lighting.key, &vw, scene.up);
    let softness = lighting.key.spread.max(0.0) * scene.radius * PENUMBRA;
    let sight = Sight {
        view: &vw,
        ortho: viewer.ortho(),
        size,
        near,
        far,
        up: scene.up,
    };
    let key_shadow = shadow_size.filter(|_| key_lit);
    let lights = key_shadow.map_or(Vec::new(), |texels| {
        cascades(&corners, toward, texels, softness, &sight)
    });
    let filling = lighting.fill.radiance().iter().any(|v| *v > 0.0);
    let fill_layer = key_shadow
        .filter(|_| effects.fill_shadows && filling)
        .and_then(|texels| {
            let toward = lighting.direction_in(&lighting.fill, &vw, scene.up);
            whole_cascade(&corners, toward, texels, scene.up)
        });
    let key_layers = lights.len();
    let lights: Vec<Cascade> = lights.into_iter().chain(fill_layer).collect();
    let sun_layers = lights.len();
    let sky_size = (realtime && sky).then(|| {
        (effects.shadow_size / SKY_SHARE).clamp(64, state.device.limits().max_texture_dimension_2d)
    });
    let (skies, sky_light): (Vec<Cascade>, Vec<f32>) = sky_size
        .into_iter()
        .flat_map(|texels| {
            let (corners, sight) = (&corners, &sight);
            let patches = viewer.sky_patches().into_iter();
            patches.filter_map(move |(toward, light)| {
                Some((sky_cascade(corners, toward, texels, sight)?, light))
            })
        })
        .unzip();
    let casters: Vec<AreaLight> = panels
        .iter()
        .copied()
        .chain(lamps.iter().map(|l| l.caster(scene.up)))
        .collect();
    let free_layers = state.device.limits().max_texture_array_layers as usize - sun_layers;
    let cones: Vec<(usize, Cone)> = shadow_size.map_or(Vec::new(), |texels| {
        let cone = |light| Cone::around(light, &corners, &sight, texels);
        let made = casters
            .iter()
            .enumerate()
            .filter(|(i, _)| *i < panels.len() || lamps[*i - panels.len()].spot.is_some());
        made.filter_map(|(i, light)| Some((i, cone(light)?)))
            .take(free_layers)
            .collect()
    });
    let flat = |light: &Cascade, size: Option<u32>| {
        let texels = size.unwrap_or(1) as f32 / (2.0 * light.radius);
        let sharpness: Sharpness = Box::new(move |_| texels);
        (light.matrix, sharpness)
    };
    let suns = lights.iter().map(|light| flat(light, shadow_size));
    let coned = cones.iter().map(|(i, cone)| {
        let (light, texels) = (&casters[*i], shadow_size.unwrap_or(1) as f32);
        let sharpness: Sharpness = Box::new(move |own| cone.texels_per_unit(light, own, texels));
        (cone.matrix, sharpness)
    });
    let shadow_spans: Vec<Vec<(usize, Vec<Span>)>> = suns
        .chain(coned)
        .chain(skies.iter().map(|sky| flat(sky, sky_size)))
        .map(|(matrix, sharpness)| {
            solid
                .iter()
                .filter_map(|i| {
                    let Kind::Batch(b) = items[*i].kind else {
                        return None;
                    };
                    let batch = &uploaded.batches[b];
                    let boxes = (&items[*i].corners, &items[*i].members[..]);
                    let spans = sieve.spans(
                        (b, batch),
                        boxes,
                        &matrix,
                        &sharpness,
                        &mut drawn.shadow_coarser,
                    );
                    let shown: u64 = spans.iter().map(Span::triangles).sum();
                    drawn.shadow_triangles += shown;
                    drawn.shadow_triangles_skipped +=
                        (batch.count as u64 / 3).saturating_sub(shown);
                    if spans.is_empty() {
                        drawn.shadow_batches_skipped += 1;
                        return None;
                    }
                    drawn.shadow_batches += 1;
                    need_rigs(batch);
                    Some((*i, spans))
                })
                .collect()
        })
        .collect();
    drawn.rigs_skipped = rigs_needed.iter().filter(|needed| !**needed).count() as u32;
    let mut used: Vec<bool> = items.iter().map(|item| item.seen).collect();
    for (i, _) in shadow_spans.iter().flatten() {
        used[*i] = true;
    }
    let paging = state.pipelines.built.build.paging;
    let placed: Vec<usize> = (0..items.len()).filter(|i| used[*i]).collect();
    let mut spots = vec![0u64; items.len()];
    for (rank, i) in placed.iter().enumerate() {
        let place = match items[*i].kind {
            _ if paging.draws == 1 => rank,
            Kind::Batch(b) => b,
            Kind::Stroke(s) => uploaded.batches.len() + s,
        };
        spots[*i] = place as u64;
    }
    for (item, draw) in items.iter().zip(&mut draws) {
        draw.lamps = local::reaching(&lamps, &item.corners);
    }
    let page_of = |i: usize| (spots[i] / paging.draws) as u32;
    let at = |i: usize| page_of(i) as u64 * paging.bytes + spots[i] % paging.draws * DRAW_BYTES;
    drawn.uniforms = placed.len() as u32;
    let pages = placed.last().map_or(0, |i| page_of(*i) as u64 + 1);
    let written: Vec<(u64, Vec<u8>)> = placed
        .chunk_by(|a, b| page_of(*b) - page_of(*a) <= 1)
        .map(|run| {
            let first = at(run[0]);
            let end = at(run[run.len() - 1]) + DRAW_BYTES;
            let mut bytes = vec![0u8; (end - first) as usize];
            for i in run {
                let from = (at(*i) - first) as usize;
                bytes[from..from + DRAW_BYTES as usize]
                    .copy_from_slice(bytemuck::bytes_of(&draws[*i]));
            }
            (first, bytes)
        })
        .collect();
    let mapped = shadow_size.is_some() && effects.soft_shadows;
    let casting: Vec<Cascade> = lights.iter().chain(&skies).copied().collect();
    let screening = matches!(mode, Mode::Raster)
        && (mapped || touching || cones.iter().any(|(i, _)| *i < panels.len()));
    let veils: Vec<(usize, usize)> = solid
        .iter()
        .filter(|_| matches!(mode, Mode::Raster) && (occluded || touching))
        .filter(|i| items[**i].strands && items[**i].seen)
        .filter_map(|i| match items[*i].kind {
            Kind::Batch(b) => Some((*i, b)),
            Kind::Stroke(_) => None,
        })
        .collect();
    let mut area_rows: Vec<_> = panels
        .iter()
        .enumerate()
        .map(|(i, light)| {
            let own = cones.iter().position(|(panel, _)| *panel == i);
            area::packed(
                light,
                scene.up,
                own.map(|at| ((sun_layers + at) as u32, &cones[at].1)),
            )
        })
        .collect();
    area_rows.extend(lamps.iter().enumerate().map(|(i, light)| {
        let own = cones.iter().position(|(at, _)| *at == panels.len() + i);
        local::packed(
            light,
            scene.up,
            own.map(|at| ((sun_layers + at) as u32, &cones[at].1)),
        )
    }));
    let haze = Fog::packed(viewer.fog.filter(|_| !untouched));
    let frame = FrameUniform {
        fog_colour: haze.colour,
        fog_shape: haze.shape,
        light_proj: std::array::from_fn(|i| casting.get(i).map_or([[0.0; 4]; 4], |c| c.matrix)),
        cascades: std::array::from_fn(|i| {
            if let Some(sky) = i.checked_sub(sun_layers).and_then(|i| skies.get(i)) {
                let near = scene.radius * effects.occlusion_radius;
                return [
                    sky_light[i - sun_layers],
                    0.0,
                    near * SKY_SPREAD * 0.5 / sky.radius,
                    SKY_SPREAD,
                ];
            }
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
        strands: strand_depths(&items, &vw, !veils.is_empty()),
        areas: [
            panels.len() as f32,
            if screening && cones.iter().any(|(i, _)| *i < panels.len()) {
                1.0
            } else {
                0.0
            },
            lamps.len() as f32,
            0.0,
        ],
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
        view_proj,
        eye: [vw.eye[0], vw.eye[1], vw.eye[2], 1.0],
        key: four(toward, lighting.exposure),
        fill: four(
            lighting.direction_in(&lighting.fill, &vw, scene.up),
            if touching {
                scene.radius * effects.contact_shadows
            } else {
                0.0
            },
        ),
        key_radiance: four(lighting.key.radiance(), lighting.key.spread.max(0.0)),
        fill_radiance: four(
            lighting.fill.radiance(),
            if sun_layers > key_layers {
                sun_layers as f32
            } else {
                0.0
            },
        ),
        sky: four(viewer.ambient().0, skies.len() as f32),
        ground: four(viewer.ambient().1, sun_layers as f32),
        cap: {
            let c = rgb(style.cap);
            [c[0], c[1], c[2], 1.0]
        },
        clip: clip.unwrap_or([0.0, 0.0, 1.0, 0.0]),
        viewport: [
            size[0] as f32,
            size[1] as f32,
            if clip.is_some() { 1.0 } else { 0.0 },
            each as f32,
        ],
        forward: four(vw.forward, scene.up.flag()),
        debug: [viewer.mode as u32 as f32, near, far, ppp.max(1.0)],
        right: four(vw.right, vw.focal),
        up: four(vw.up, if viewer.ortho() { vw.dist } else { 0.0 }),
        env: viewer.environment.as_ref().map_or([0.0; 4], |e| {
            [e.turn, e.strength, if e.backdrop { 1.0 } else { 0.0 }, 1.0]
        }),
    };
    let stage_view = StageView::new(&vw, frame.view_proj, viewer.ortho(), (near, far), size);
    let bias = ((widest * 0.5 + 1.0) * 100.0).round() as i32;
    if canvas.draws.pages < pages || canvas.draws.paging != paging {
        canvas.draws = state.draw_table(pages.max(1).next_power_of_two());
    }
    let device = state.device.clone();
    let queue = state.queue.clone();
    let mark = state.mark.clone();
    let mark = |encoder: &mut wgpu::CommandEncoder, label| {
        if let Some(mark) = &mark {
            mark(encoder, label);
        }
    };
    let timed = |label| PassTiming {
        timer: state.timer.as_ref(),
        label,
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    mark(&mut encoder, "start");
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
            let fitted = uploaded.fitted.as_ref().filter(|_| shared);
            drawn.vertices_deformed = state.deformer.run(
                gpu,
                (&mut encoder, timed("deform")),
                (&viewer.rigs, &rigs_needed),
                (&uploaded.firsts, fitted.map(|f| &f.reached[..])),
                deformed,
            );
        }
        mark(&mut encoder, "deform");
    }
    let mut painted = Painted {
        hardware: state.tracer.as_ref().is_some_and(|t| t.hardware),
        ..Painted::default()
    };
    if area_rows.is_empty() {
        canvas.areas = None;
    } else {
        let wanted = area_rows.len() as u32;
        if canvas.areas.as_ref().map(|t| t.texture.height()) != Some(wanted) {
            canvas.areas = Some(AreaTable::new(&device, wanted));
        }
        if let Some(table) = &canvas.areas {
            table.write(&queue, &area_rows);
        }
    }
    let mut present = None;
    if let Some(trace) = trace {
        let snapshot = Snapshot {
            scene: scene.id,
            camera: viewer.camera,
            vantage: viewer.vantage,
            looks: viewer.looks.to_vec(),
            cut: viewer.cut,
            style,
            trace,
            mode: viewer.mode,
            environment: viewer.environment.clone(),
            areas: panels.clone(),
            fog: viewer.fog,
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
            fog: haze,
            view: &vw,
            up: scene.up,
            ortho: viewer.ortho(),
            clip_depths: viewer.vantage.map(|p| (p.near, p.far)),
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
            areas: panels.len() as u32,
        };
        let frame_data = Frame {
            looks,
            style: &style,
            vertices,
            sky: sky_buffers,
            areas: canvas.areas.as_ref().map_or(&state.white, |t| &t.view),
        };
        if offline {
            while target.samples < trace.samples {
                let count = trace.per_frame.min(trace.samples - target.samples);
                let mut chunk = device.create_command_encoder(&Default::default());
                tracer.dispatch(
                    &device,
                    &queue,
                    (&mut chunk, timed("trace")),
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
                (&mut encoder, timed("trace")),
                traced,
                &frame_data,
                target,
                &shot,
                count,
            );
            mark(&mut encoder, "trace");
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
    let fitted = uploaded.fitted.as_ref();
    let mut order: Vec<usize> = (0..items.len())
        .filter(|i| items[*i].seen && !items[*i].see_through)
        .collect();
    if rules.front_to_back && viewer.mode != RenderMode::Overdraw {
        front_to_back(&mut order, |i| {
            (nearest(&items[i].corners, &vw), hull(&items[i].corners))
        });
    }
    let mut behind: Vec<usize> = (0..items.len())
        .filter(|i| items[*i].seen && items[*i].see_through)
        .collect();
    behind.sort_by(|a, b| items[*b].distance.total_cmp(&items[*a].distance));
    let sorts = present.is_none() && viewer.mode != RenderMode::Overdraw;
    let pieces = if sorts {
        blended_pieces((viewer, uploaded), (&items, &behind))
    } else {
        Vec::new()
    };
    let mut in_runs = vec![false; items.len()];
    for piece in &pieces {
        in_runs[piece.item] = true;
    }
    drawn.triangles_sorted = pieces.len() as u32;
    let sorted = &mut canvas.sorted;
    if sorted.update(Eye::of(&vw, viewer.ortho()), &behind, pieces) && !sorted.indices.is_empty() {
        let bytes: &[u8] = bytemuck::cast_slice(&sorted.indices);
        let holds = |b: &wgpu::Buffer| b.size() >= bytes.len() as u64;
        match sorted.buffer.as_ref().filter(|b| holds(b)) {
            Some(buffer) => queue.write_buffer(buffer, 0, bytes),
            None => {
                let usage = wgpu::BufferUsages::INDEX;
                let made = trace::buffer_with(&device, &queue, "scene3d sorted", bytes, usage);
                sorted.buffer = Some(made);
            }
        }
    }
    let runs = sorted.steps.iter().filter(|s| matches!(s, Step::Run(..)));
    drawn.sorted_draws = runs.count() as u32;
    order.extend(behind);
    if present.is_some() {
        order.retain(|i| matches!(items[*i].kind, Kind::Stroke(_)) || !items[*i].see_through);
    }
    let shares = present.is_none() && viewer.mode != RenderMode::Overdraw;
    let mut ahead: Vec<usize> = order
        .iter()
        .copied()
        .filter(|i| matches!(items[*i].kind, Kind::Batch(_)) && items[*i].ahead().is_some())
        .collect();
    let mut shown: Vec<Shown> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if item.seen && matches!(item.kind, Kind::Batch(_)) {
            shown.push(Shown {
                item: i,
                screen: on_screen(&item.corners, &view_proj),
                depth: nearest(&item.corners, &vw),
                triangles: item.triangles(),
            });
        }
    }
    let scene_triangles: u64 = shown.iter().map(|s| s.triangles).sum();
    let (mut solids, mut fronts) = (vec![false; items.len()], vec![false; items.len()]);
    for i in &ahead {
        solids[*i] = true;
        fronts[*i] = !items[*i].strands;
    }
    let mut first_ahead: Vec<usize> = Vec::new();
    let mut questions: Vec<usize> = Vec::new();
    if shares && state.hidden.supported() && rules.occlusion != When::Never {
        let offered: Vec<&Shown> = shown.iter().filter(|s| fronts[s.item]).collect();
        first_ahead = occluders(&offered, scene_triangles);
        questions = match rules.occlusion {
            When::Worthwhile => worth_asking(&shown, &first_ahead),
            _ => shown
                .iter()
                .map(|s| s.item)
                .filter(|i| !first_ahead.contains(i))
                .collect(),
        };
        questions.retain(|i| !in_runs[*i] && before_eye(&items[*i].corners, &view_proj));
        questions.truncate(wgpu::QUERY_SET_MAX_QUERIES as usize);
        if first_ahead.is_empty() || questions.is_empty() {
            first_ahead.clear();
            questions.clear();
        }
    }
    drawn.occlusion = !questions.is_empty();
    let pixels = size[0] as f32 * size[1] as f32;
    let lit = shadow_size.is_some() || occluded;
    let lit = lit && viewer.mode == RenderMode::Shaded;
    shown.retain(|s| solids[s.item]);
    drawn.prepass = shares
        && match rules.prepass {
            When::Never => false,
            When::Always => !ahead.is_empty(),
            When::Worthwhile => prepass_pays(&shown, pixels, lit),
        };
    let settles = drawn.prepass && !state.tiled;
    let fill = |item: &Item| match (present.is_some(), viewer.mode, item.see_through) {
        (true, _, _) => Fill::DepthOnly,
        (_, RenderMode::Overdraw, _) => Fill::Additive,
        (_, _, true) => Fill::SeeThrough,
        _ if item.strands && settles => Fill::Settled,
        _ if item.strands => Fill::Covered,
        _ => Fill::Opaque,
    };
    let solids_first = order.iter().filter(|i| !items[**i].see_through).count();
    let laid = |i: &usize| solids[*i] || matches!(items[*i].kind, Kind::Stroke(_));
    if paging.draws > 1 && drawn.prepass && order[..solids_first].iter().all(laid) {
        order[..solids_first].sort_unstable();
        ahead.sort_unstable();
    }
    if drawn.prepass && !drawn.occlusion {
        first_ahead.clone_from(&ahead);
    }
    for (question, i) in questions.iter().enumerate() {
        items[*i].question = Some(question);
    }
    let boxes: Vec<([V3; 8], &[Span])> = questions
        .iter()
        .map(|i| (grown(&items[*i].corners), &items[*i].spans[..]))
        .collect();
    canvas.asked = drawn.occlusion.then(|| {
        let layout = &state.pipelines.frame_layout;
        state.hidden.ask((&device, &queue), layout, &boxes)
    });
    let second_ahead: Vec<usize> = if drawn.occlusion && drawn.prepass {
        let rest = ahead.iter().filter(|i| !first_ahead.contains(i));
        rest.copied().collect()
    } else {
        Vec::new()
    };
    painted.drawn = drawn;
    for i in first_ahead.iter().chain(&second_ahead) {
        if let (Kind::Batch(b), Some(fill)) = (&items[*i].kind, items[*i].ahead()) {
            let shader = uploaded.batches[*b].shader;
            let kind = (fill, items[*i].one_sided());
            state.pipelines.surface(&device, shader, kind, bias);
        }
    }
    for item in &items {
        match item.kind {
            Kind::Batch(b) => {
                let shader = uploaded.batches[b].shader;
                state.pipelines.set(&device, shader);
                if !item.seen {
                    continue;
                }
                let kind = (fill(item), false);
                state.pipelines.surface(&device, shader, kind, bias);
                if item.strands && matches!(fill(item), Fill::Covered | Fill::Settled) {
                    let kind = (Fill::Fringe, false);
                    state.pipelines.surface(&device, shader, kind, bias);
                }
            }
            Kind::Stroke(_) => {
                state.pipelines.line(&device, item.see_through);
            }
        }
    }
    queue.write_buffer(&canvas.frame, 0, bytemuck::bytes_of(&frame));
    for (at, bytes) in &written {
        queue.write_buffer(&canvas.draws.buffer, *at, bytes);
    }
    let raster = present.is_none();
    let effects = super::Effects {
        reflections: effects.reflections && raster,
        ..effects
    };
    let wants_depth = !untouched && stages.need_depth(&effects);
    let wants_surface = !untouched && stages.need_surface(&effects);
    let screened = (occluded || screening || !skies.is_empty()) && raster;
    let scattering = if raster { scattering } else { 0 };
    let wants_depth = wants_depth || scattering > 0;
    let layers = if raster { sun_layers + cones.len() } else { 0 };
    let coned = cones.iter().map(|(_, cone)| cone.matrix);
    let light_matrices: Vec<[[f32; 4]; 4]> = lights
        .iter()
        .map(|c| c.matrix)
        .chain(coned)
        .chain(skies.iter().map(|c| c.matrix))
        .collect();
    if raster {
        while canvas.area_frames.len() < cones.len() {
            let layout = &state.pipelines.frame_layout;
            canvas.area_frames.push(FrameBinding::new(&device, layout));
        }
        for ((_, cone), own) in cones.iter().zip(&canvas.area_frames) {
            let mut frame = frame;
            frame.light_proj[0] = cone.matrix;
            queue.write_buffer(&own.buffer, 0, bytemuck::bytes_of(&frame));
        }
    }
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
        canvas.shadow = Some(ShadowMap::new(
            &device,
            texels,
            layers as u32,
            state.resolved,
        ));
    }
    let sky_layers = if raster { skies.len() } else { 0 };
    if let Some(texels) = sky_size
        && sky_layers
            > canvas
                .sky_shadow
                .as_ref()
                .filter(|s| s.size == texels)
                .map_or(0, |s| s.layers.len())
    {
        canvas.sky_shadow = Some(ShadowMap::new(
            &device,
            texels,
            sky_layers as u32,
            state.resolved,
        ));
    }
    if (screened || wants_depth) && canvas.occlusion.is_none() {
        canvas.occlusion = Some(state.occlusion.targets(&device, size, DEPTH, &canvas.frame));
    }
    let coning = cones.iter().any(|(i, _)| *i < panels.len());
    let wanted = (raster && coning).then_some(panels.len() as u32);
    if canvas.area_screens.as_ref().map(|s| s.lights) != wanted {
        canvas.area_screens = wanted.zip(canvas.occlusion.as_ref()).map(|(lights, to)| {
            let shape = (size, lights, state.resolved);
            state
                .occlusion
                .area_screens(&device, shape, to, &canvas.frame)
        });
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
    if !veils.is_empty() && canvas.veil.is_none() {
        let veil = attachment(&device, "scene3d strand veil", Shape::flat(size, HDR));
        canvas.veil = Some(veil.create_view(&Default::default()));
    }
    let veil = canvas.veil.as_ref().filter(|_| !veils.is_empty());
    let shadow = canvas.shadow.as_ref().filter(|_| layers > 0);
    let sky_shadow = canvas.sky_shadow.as_ref().filter(|_| sky_layers > 0);
    let sky_view = sky_shadow.map_or(&state.no_shadow, |map| &map.whole);
    let occlusion = canvas.occlusion.as_ref().filter(|_| screened);
    let surface_depth = canvas
        .occlusion
        .as_ref()
        .filter(|_| screened || wants_depth)
        .map(|t| &t.depth);
    let reflections = viewer
        .environment
        .as_ref()
        .and_then(|e| state.skies.get(&e.map.id()))
        .map_or(&state.ibl.blank, |sky| &sky.reflections);
    let area_table = canvas.areas.as_ref().map_or(&state.white, |t| &t.view);
    let light_with = |(shadow_view, sky_view), screen_view, spread, depth, areas| {
        use wgpu::BindingResource::{Sampler, TextureView};
        bind(
            &device,
            &state.pipelines.light_layout,
            &[
                (0, TextureView(reflections)),
                (1, TextureView(&state.ibl.table)),
                (2, TextureView(shadow_view)),
                (3, Sampler(&state.shadow_sampler)),
                (4, TextureView(screen_view)),
                (5, Sampler(&state.ibl.sampler)),
                (6, TextureView(spread)),
                (7, TextureView(depth)),
                (8, TextureView(shadow_view)),
                (9, TextureView(area_table)),
                (10, TextureView(areas)),
                (11, TextureView(sky_view)),
            ],
        )
    };
    let depth_group = light_with(
        (&state.no_shadow, &state.no_shadow),
        &state.white,
        &state.white,
        &state.no_depth,
        &state.no_areas,
    );
    let asked = canvas.asked.as_ref();
    let conditional = std::cell::Cell::new(0);
    let calls = std::cell::Cell::new(0);
    let table = (&canvas.draws.group, paging.bytes as u32);
    let begin = |pass: &mut wgpu::RenderPass, lights: &wgpu::BindGroup| {
        pass.set_bind_group(0, &canvas.frame_group, &[]);
        pass.set_bind_group(3, lights, &[]);
    };
    let bound = |i: usize, pipeline, material| Bound {
        pipeline,
        page: page_of(i),
        material,
        vertices,
        indices: fitted.map(|f| &f.indices),
    };
    let spread = |to: &mut Recorder, item: &Item| match (asked, item.question) {
        (Some(asked), Some(question)) => {
            conditional.set(conditional.get() + 1);
            to.draw_asked(asked, question, &item.spans);
        }
        _ => to.draw(&item.spans, 0),
    };
    for (round, group) in [&first_ahead, &second_ahead].into_iter().enumerate() {
        if group.is_empty() {
            continue;
        }
        let load = if round == 0 {
            wgpu::LoadOp::Clear(1.0)
        } else {
            wgpu::LoadOp::Load
        };
        let asking = asked.filter(|_| round == 0);
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene3d ahead"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &canvas.depth,
                    depth_ops: Some(wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: timed("depth prepass").render(),
                occlusion_query_set: asking.map(Asked::queries),
                multiview_mask: None,
            });
            begin(&mut pass, &depth_group);
            let mut to = Recorder::new(&mut pass, table, &calls);
            for i in group {
                let item = &items[*i];
                let (Kind::Batch(b), Some(fill)) = (&item.kind, item.ahead()) else {
                    continue;
                };
                let batch = &uploaded.batches[*b];
                let key = (batch.shader, fill, bias, item.one_sided());
                let material = (fill == Fill::AheadStrands).then(|| batch.material());
                to.bind(bound(*i, &state.pipelines.built.surfaces[&key], material));
                spread(&mut to, item);
            }
            drop(to);
            if let Some(asked) = asking {
                state.hidden.test(&mut pass, asked);
            }
        }
        if let Some(asked) = asking {
            let timing = timed("depth prepass");
            state.hidden.settle(&mut encoder, timing, asked);
        }
        mark(&mut encoder, "depth prepass");
    }
    let shadow_layers = shadow
        .into_iter()
        .flat_map(|map| map.layers.iter().take(layers).enumerate())
        .chain(
            sky_shadow
                .into_iter()
                .flat_map(|map| map.layers.iter().take(sky_layers).enumerate())
                .map(|(i, view)| (layers + i, view)),
        );
    let depth_only = shadow_layers
        .map(|(i, view)| (DepthTarget::Shadow(i), view))
        .chain(surface_depth.map(|view| (DepthTarget::Surface, view)));
    for (target, view) in depth_only {
        let label = match target {
            DepthTarget::Shadow(_) => "shadow maps",
            DepthTarget::Surface => "surface depth",
        };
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
            timestamp_writes: timed(label).render(),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        begin(&mut pass, &depth_group);
        let cone = match target {
            DepthTarget::Shadow(layer) if layer < layers => layer.checked_sub(sun_layers),
            _ => None,
        };
        if let Some(cone) = cone {
            pass.set_bind_group(0, &canvas.area_frames[cone].group, &[]);
        }
        let mut to = Recorder::new(&mut pass, table, &calls);
        let shown: Vec<(usize, &[Span])> = match target {
            DepthTarget::Shadow(layer) => shadow_spans[layer]
                .iter()
                .map(|(i, spans)| (*i, &spans[..]))
                .collect(),
            DepthTarget::Surface => solid.iter().map(|i| (*i, &items[*i].spans[..])).collect(),
        };
        for (i, spans) in shown.iter().filter(|(_, spans)| !spans.is_empty()) {
            if let Kind::Batch(b) = items[*i].kind {
                let batch = &uploaded.batches[b];
                let set = &state.pipelines.built.shaders[batch.shader];
                let (pipelines, instance) = match target {
                    DepthTarget::Shadow(_) if cone.is_some() => (&set.shadow_depth, 0),
                    DepthTarget::Shadow(i) if i >= layers => {
                        (&set.shadow_depth, (i - cones.len()) as u32)
                    }
                    DepthTarget::Shadow(i) => (&set.shadow_depth, i as u32),
                    DepthTarget::Surface => (&set.surface_depth, 0),
                };
                let cover = items[*i].cover;
                let material = (cover == Cover::Textured).then(|| batch.material());
                to.bind(bound(*i, &pipelines[cover as usize], material));
                match target {
                    DepthTarget::Shadow(_) => to.draw(spans, instance),
                    DepthTarget::Surface => spread(&mut to, &items[*i]),
                }
            }
        }
        drop(to);
        for stage in &stages.scene {
            stage.draw_depth(&mut pass, target);
        }
        drop(pass);
        mark(&mut encoder, label);
    }
    if let (Some(veil), Some(depth)) = (veil, surface_depth) {
        {
            let timing = timed("strand veil");
            let mut pass = over_depth((&mut encoder, timing), "scene3d veil", &[veil], depth);
            begin(&mut pass, &depth_group);
            let mut to = Recorder::new(&mut pass, table, &calls);
            for (i, b) in &veils {
                let batch = &uploaded.batches[*b];
                let pipeline = &state.pipelines.built.shaders[batch.shader].veil;
                to.bind(bound(*i, pipeline, Some(batch.material())));
                spread(&mut to, &items[*i]);
            }
        }
        mark(&mut encoder, "strand veil");
    }
    let window = drawn_window(viewer.region.filter(|_| trace.is_none()), size, each);
    if let Some(targets) = occlusion {
        let targets = (targets, veil.unwrap_or(&state.white));
        let map = shadow.map_or(&state.no_shadow, |map| &map.whole);
        let maps = (map, sky_view, &state.shadow_sampler);
        let label = "screen shadows and occlusion";
        state
            .occlusion
            .gather(&device, (&mut encoder, timed(label)), targets, maps, window);
        if let Some(screens) = &canvas.area_screens {
            let maps = (map, area_table);
            let timing = timed("area shadows");
            state.occlusion.shade_areas(
                &device,
                (&mut encoder, timing),
                (targets.0, screens),
                maps,
                window,
            );
        }
        mark(&mut encoder, label);
    }
    let shadow_view = (shadow.map_or(&state.no_shadow, |map| &map.whole), sky_view);
    let screen_view = occlusion.map_or(&state.white, |t| &t.smoothed);
    let area_view = canvas
        .area_screens
        .as_ref()
        .map_or(&state.no_areas, |s| &s.whole);
    let unlit_group = light_with(
        shadow_view,
        screen_view,
        &state.white,
        &state.no_depth,
        area_view,
    );
    let scatter = canvas.scatter.as_ref().filter(|_| scattering > 0);
    let light_group = light_with(
        shadow_view,
        screen_view,
        scatter.map_or(&state.white, |t| &t.spread),
        surface_depth.unwrap_or(&state.no_depth),
        area_view,
    );
    if let (Some(targets), Some(depth)) = (scatter, surface_depth) {
        {
            let light = [&targets.light];
            let timing = timed("skin scatter");
            let mut pass = over_depth((&mut encoder, timing), "scene3d skin light", &light, depth);
            begin(&mut pass, &unlit_group);
            let mut to = Recorder::new(&mut pass, table, &calls);
            for (i, b) in &skins {
                let batch = &uploaded.batches[*b];
                let pipeline = &state.pipelines.built.shaders[batch.shader].scatter;
                to.bind(bound(*i, pipeline, Some(batch.material())));
                spread(&mut to, &items[*i]);
            }
        }
        state.scatter.spread(
            &queue,
            (&mut encoder, timed("skin scatter")),
            targets,
            scattering,
        );
        mark(&mut encoder, "skin scatter");
    }
    let surface = canvas.surface.as_ref().filter(|_| wants_surface);
    if let (Some(surface), Some(depth)) = (surface, surface_depth) {
        let targets = [
            &surface.normal_roughness,
            &surface.specular,
            &surface.mirrored,
        ];
        let timing = timed("surface buffers");
        let mut pass = over_depth(
            (&mut encoder, timing),
            "scene3d surface buffers",
            &targets,
            depth,
        );
        begin(&mut pass, &unlit_group);
        let mut to = Recorder::new(&mut pass, table, &calls);
        for i in solid.iter().filter(|i| items[**i].seen) {
            if let Kind::Batch(b) = items[*i].kind {
                let batch = &uploaded.batches[b];
                let pipeline = &state.pipelines.built.shaders[batch.shader].buffers;
                to.bind(bound(*i, pipeline, Some(batch.material())));
                spread(&mut to, &items[*i]);
            }
        }
        drop(to);
        drop(pass);
        mark(&mut encoder, "surface buffers");
    }
    let solid_count = order.iter().filter(|i| !items[**i].see_through).count();
    let front = &order[..solid_count];
    let mut fringes: Vec<usize> = front.to_vec();
    fringes.retain(|i| matches!(fill(&items[*i]), Fill::Covered | Fill::Settled));
    if !fringes.is_empty() && canvas.fringe.is_none() {
        canvas.fringe = Some(state.fringe.targets(&device, size));
    }
    let fringe = canvas.fringe.as_ref().filter(|_| !fringes.is_empty());
    let mut strands_at = EMPTY;
    for i in &fringes {
        let (low, high) = on_screen(&items[*i].corners, &view_proj);
        grow(&mut strands_at, low);
        grow(&mut strands_at, high);
    }
    let strands_at = scissor(&strands_at, size);
    let sorted = canvas.sorted.buffer.as_ref();
    let paint = painter(|to, i, fill, run| {
        let item = &items[i];
        match item.kind {
            Kind::Batch(b) => {
                let batch = &uploaded.batches[b];
                let key = (batch.shader, fill, bias, false);
                let pipeline = &state.pipelines.built.surfaces[&key];
                let whole = bound(i, pipeline, Some(batch.material()));
                match (run, sorted) {
                    (Some(run), Some(_)) => {
                        to.bind(Bound {
                            indices: sorted,
                            ..whole
                        });
                        to.draw(&[run], 0);
                    }
                    _ => {
                        to.bind(whole);
                        spread(to, item);
                    }
                }
            }
            Kind::Stroke(s) => {
                let stroke = &uploaded.strokes[s];
                to.bind(Bound {
                    vertices: &stroke.segments,
                    ..bound(i, &state.pipelines.built.lines[&item.see_through], None)
                });
                to.draw_strokes(stroke.count);
            }
        }
    });
    let mut pass = {
        let opening = Opening {
            kept: false,
            depth_laid: !first_ahead.is_empty(),
            last: fringe.is_none(),
        };
        let mut pass = scene_pass(&mut encoder, timed("scene"), canvas, opening);
        if let (Some(group), Some(tracer)) = (&present, &state.tracer) {
            pass.set_pipeline(&tracer.present);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_bind_group(0, &canvas.frame_group, &[]);
        if present.is_none() {
            let sky = viewer
                .environment
                .as_ref()
                .filter(|e| e.backdrop)
                .and_then(|light| state.skies.get(&light.map.id()));
            if let Some(sky) = sky {
                pass.set_pipeline(&state.pipelines.backdrop);
                pass.set_bind_group(1, &sky.group, &[]);
                pass.draw(0..3, 0..1);
            } else if haze.thick() {
                pass.set_pipeline(&state.pipelines.haze);
                pass.draw(0..3, 0..1);
            }
        }
        begin(&mut pass, &light_group);
        let mut to = Recorder::new(&mut pass, table, &calls);
        for i in front {
            paint(&mut to, *i, fill(&items[*i]), None);
        }
        drop(to);
        if !untouched {
            for stage in &stages.scene {
                stage.draw(&mut pass);
            }
            begin(&mut pass, &light_group);
        }
        pass
    };
    if let Some(targets) = fringe {
        drop(pass);
        let mut edges = targets.gather(&mut encoder, timed("scene"), &canvas.depth);
        begin(&mut edges, &light_group);
        let [x, y, w, h] = strands_at;
        edges.set_scissor_rect(x, y, w, h);
        let mut to = Recorder::new(&mut edges, table, &calls);
        for i in fringes {
            paint(&mut to, i, Fill::Fringe, None);
        }
        drop(to);
        drop(edges);
        let opening = Opening {
            kept: true,
            depth_laid: true,
            last: true,
        };
        pass = scene_pass(&mut encoder, timed("scene"), canvas, opening);
        pass.set_scissor_rect(x, y, w, h);
        state.fringe.lay(&mut pass, targets);
        pass.set_scissor_rect(0, 0, size[0], size[1]);
        begin(&mut pass, &light_group);
    }
    let mut to = Recorder::new(&mut pass, table, &calls);
    for step in &canvas.sorted.steps {
        match step {
            Step::Whole(i) => paint(&mut to, *i, fill(&items[*i]), None),
            Step::Run(i, range) => {
                let run = Span {
                    indexed: true,
                    range: range.clone(),
                };
                paint(&mut to, *i, fill(&items[*i]), Some(run));
            }
        }
    }
    drop(to);
    drop(pass);
    mark(&mut encoder, "scene");
    painted.drawn.conditional_draws = conditional.get();
    painted.drawn.draw_calls = calls.get();
    let finish = Composite {
        background: rgb(style.background),
        unlit: haze.brightest_unlit(rgb(style.background)),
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
        (shown, &mark, state.timer.as_ref()),
    );
    if each > 1 {
        let gpu = (&device, &queue);
        let timing = timed("average");
        state
            .post
            .average(gpu, (&mut encoder, timing), shown, output, each);
        mark(&mut encoder, "average");
    }
    if let Some(timer) = &state.timer {
        timer.resolve(&mut encoder);
    }
    queue.submit([encoder.finish()]);
    painted
}

fn painter<'a, F>(paint: F) -> F
where
    F: Fn(&mut Recorder<'a, '_, '_>, usize, Fill, Option<Span>),
{
    paint
}

fn scissor((lo, hi): &Aabb, size: [u32; 2]) -> [u32; 4] {
    let [w, h] = size.map(|v| v as f32);
    let left = ((lo[0] * 0.5 + 0.5) * w).floor().clamp(0.0, w);
    let right = ((hi[0] * 0.5 + 0.5) * w).ceil().clamp(left, w);
    let top = ((0.5 - hi[1] * 0.5) * h).floor().clamp(0.0, h);
    let foot = ((0.5 - lo[1] * 0.5) * h).ceil().clamp(top, h);
    [left, top, right - left, foot - top].map(|v| v as u32)
}

struct Opening {
    kept: bool,
    depth_laid: bool,
    last: bool,
}

fn scene_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    timing: PassTiming,
    canvas: &Canvas,
    opening: Opening,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("scene3d"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &canvas.multisampled,
            depth_slice: None,
            resolve_target: canvas.resolved.as_ref().filter(|_| opening.last),
            ops: wgpu::Operations {
                load: if opening.kept {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                },
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &canvas.depth,
            depth_ops: Some(wgpu::Operations {
                load: if opening.depth_laid {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(1.0)
                },
                store: if opening.last {
                    wgpu::StoreOp::Discard
                } else {
                    wgpu::StoreOp::Store
                },
            }),
            stencil_ops: None,
        }),
        timestamp_writes: timing.render(),
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

fn strand_depths(items: &[Item], view: &View, veiled: bool) -> [f32; 4] {
    let away = items
        .iter()
        .filter(|item| item.strands && item.seen)
        .flat_map(|item| item.corners)
        .map(|p| dot(sub(p, view.eye), view.forward));
    let (near, far) = away.fold((f32::MAX, f32::MIN), |(near, far), d| {
        (near.min(d), far.max(d))
    });
    let deep = far - near;
    [
        near,
        if deep > 0.0 { 1.0 / deep } else { 0.0 },
        if veiled { 1.0 } else { 0.0 },
        0.0,
    ]
}

fn over_depth<'a>(
    (encoder, timing): (&'a mut wgpu::CommandEncoder, PassTiming),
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
        timestamp_writes: timing.render(),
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
