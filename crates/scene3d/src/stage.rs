use super::pass::{COMMON, HDR, Shape, attachment, bind, fullscreen_with, module, run, smooth_sampler, uniform_buffer};
use super::post::{Bloom, NeutralToneMap};
use super::{DEPTH_FORMAT, Effects, FORMAT, V3, View};
use bytemuck::{Pod, Zeroable};
use std::sync::{Arc, Mutex, PoisonError};
use wgpu::BindingResource::{Sampler, TextureView};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct StageView {
    pub view_proj: [[f32; 4]; 4],
    pub eye: V3,
    pub ortho_distance: f32,
    pub right: V3,
    pub focal: f32,
    pub up: V3,
    pub near: f32,
    pub forward: V3,
    pub far: f32,
    pub size: [f32; 2],
    padding: [f32; 2],
}

impl StageView {
    pub(super) fn new(
        view: &View,
        view_proj: [[f32; 4]; 4],
        ortho: bool,
        (near, far): (f32, f32),
        size: [u32; 2],
    ) -> StageView {
        StageView {
            view_proj,
            eye: view.eye,
            ortho_distance: if ortho { view.dist } else { 0.0 },
            right: view.right,
            focal: view.focal,
            up: view.up,
            near,
            forward: view.forward,
            far,
            size: size.map(|v| v as f32),
            padding: [0.0; 2],
        }
    }

    pub fn as_bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
}

pub struct StageContext<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub input: &'a wgpu::TextureView,
    pub output: &'a wgpu::TextureView,
    pub output_format: wgpu::TextureFormat,
    pub depth: Option<&'a wgpu::TextureView>,
    pub view: &'a StageView,
    pub background: V3,
    pub effects: Effects,
}

impl StageContext<'_> {
    pub fn size(&self) -> [u32; 2] {
        self.view.size.map(|v| v as u32)
    }

    pub fn draw_fullscreen(&mut self, pipeline: &wgpu::RenderPipeline, groups: &[&wgpu::BindGroup]) {
        run(self.encoder, pipeline, groups, self.output, false);
    }
}

pub trait Stage: Send + Sync {
    fn active(&self, _effects: &Effects) -> bool {
        true
    }

    fn needs_depth(&self) -> bool {
        false
    }

    fn render(&mut self, context: &mut StageContext);
}

pub trait SceneStage: Send + Sync {
    fn bounds(&self) -> Option<(V3, V3)> {
        None
    }

    fn prepare(&mut self, _device: &wgpu::Device, _queue: &wgpu::Queue, _view: &StageView) {}

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>);
}

impl<S: Stage> Stage for Arc<Mutex<S>> {
    fn active(&self, effects: &Effects) -> bool {
        self.lock().unwrap_or_else(PoisonError::into_inner).active(effects)
    }

    fn needs_depth(&self) -> bool {
        self.lock().unwrap_or_else(PoisonError::into_inner).needs_depth()
    }

    fn render(&mut self, context: &mut StageContext) {
        self.lock().unwrap_or_else(PoisonError::into_inner).render(context);
    }
}

impl<S: SceneStage> SceneStage for Arc<Mutex<S>> {
    fn bounds(&self) -> Option<(V3, V3)> {
        self.lock().unwrap_or_else(PoisonError::into_inner).bounds()
    }

    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, view: &StageView) {
        self.lock().unwrap_or_else(PoisonError::into_inner).prepare(device, queue, view);
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.lock().unwrap_or_else(PoisonError::into_inner).draw(pass);
    }
}

pub struct Stages {
    pub scene: Vec<Box<dyn SceneStage>>,
    pub hdr: Vec<Box<dyn Stage>>,
    pub tone: Box<dyn Stage>,
    pub display: Vec<Box<dyn Stage>>,
}

impl Stages {
    pub fn standard(device: &wgpu::Device) -> Stages {
        Stages {
            scene: Vec::new(),
            hdr: vec![Box::new(Bloom::new(device))],
            tone: Box::new(NeutralToneMap::new(device)),
            display: Vec::new(),
        }
    }

    pub(super) fn need_depth(&self, effects: &Effects) -> bool {
        self.hdr
            .iter()
            .chain([&self.tone])
            .chain(&self.display)
            .any(|stage| stage.active(effects) && stage.needs_depth())
    }
}

pub struct ShaderStage {
    hdr: wgpu::RenderPipeline,
    display: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    view: wgpu::Buffer,
    values: wgpu::Buffer,
    params: Vec<[f32; 4]>,
    no_depth: wgpu::TextureView,
    depth: bool,
}

impl ShaderStage {
    pub fn new(device: &wgpu::Device, label: &str, wgsl: &str, params: &[[f32; 4]]) -> ShaderStage {
        let params = if params.is_empty() { vec![[0.0; 4]] } else { params.to_vec() };
        let count = format!("const PARAM_COUNT: u32 = {}u;", params.len());
        let vertex = module(device, "scene3d stage vertex", &[COMMON]);
        let fragment = module(device, label, &[&count, include_str!("stage.wgsl"), wgsl]);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |sample_type| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &[
                entry(0, uniform),
                entry(1, texture(wgpu::TextureSampleType::Float { filterable: true })),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(3, texture(wgpu::TextureSampleType::Depth)),
                entry(4, uniform),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |format| {
            let entries = ("fullscreen_vertex", "stage_fragment");
            fullscreen_with(device, Some(&pipeline_layout), (&vertex, &fragment), entries, format, None)
        };
        ShaderStage {
            hdr: make(HDR),
            display: make(FORMAT),
            layout,
            sampler: smooth_sampler(device),
            view: uniform_buffer(device, std::mem::size_of::<StageView>() as u64),
            values: uniform_buffer(device, params.len() as u64 * 16),
            params,
            no_depth: attachment(device, label, Shape::flat([1, 1], DEPTH_FORMAT)).create_view(&Default::default()),
            depth: false,
        }
    }

    pub fn with_depth(mut self) -> ShaderStage {
        self.depth = true;
        self
    }

    pub fn params_mut(&mut self) -> &mut [[f32; 4]] {
        &mut self.params
    }
}

impl Stage for ShaderStage {
    fn needs_depth(&self) -> bool {
        self.depth
    }

    fn render(&mut self, context: &mut StageContext) {
        context.queue.write_buffer(&self.view, 0, context.view.as_bytes());
        context.queue.write_buffer(&self.values, 0, bytemuck::cast_slice(&self.params));
        let group = bind(
            context.device,
            &self.layout,
            &[
                (0, self.view.as_entire_binding()),
                (1, TextureView(context.input)),
                (2, Sampler(&self.sampler)),
                (3, TextureView(context.depth.filter(|_| self.depth).unwrap_or(&self.no_depth))),
                (4, self.values.as_entire_binding()),
            ],
        );
        let pipeline = if context.output_format == HDR { &self.hdr } else { &self.display };
        context.draw_fullscreen(pipeline, &[&group]);
    }
}
