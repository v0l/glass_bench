use super::V3;
use super::cull::Span;
use super::gpu::{DEPTH, SAMPLES};
use super::pass::{COMMON, PassTiming, bind, module};
use super::shade::{cascade_constants, local_constants};
use super::trace::buffer_with;

const WORDS: usize = 5;
const SLOT: u64 = (WORDS * size_of::<u32>()) as u64;
const BOX: [u32; 36] = [
    0, 1, 3, 0, 3, 2, 4, 5, 7, 4, 7, 6, 0, 1, 5, 0, 5, 4, 2, 3, 7, 2, 7, 6, 0, 2, 6, 0, 6, 4, 1, 3,
    7, 1, 7, 5,
];

struct Pipelines {
    boxes: wgpu::RenderPipeline,
    drop: wgpu::ComputePipeline,
    faces: wgpu::Buffer,
}

pub(super) struct Hidden {
    supported: bool,
    pipelines: Option<Pipelines>,
}

pub(super) struct Asked {
    corners: wgpu::Buffer,
    queries: wgpu::QuerySet,
    samples: wgpu::Buffer,
    draws: wgpu::Buffer,
    group: wgpu::BindGroup,
    boxes: u32,
    slots: u32,
    first: Vec<u32>,
}

impl Asked {
    pub fn queries(&self) -> &wgpu::QuerySet {
        &self.queries
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, question: usize, spans: &[Span]) {
        for (slot, span) in (self.first[question]..).zip(spans) {
            let at = slot as u64 * SLOT;
            if span.indexed {
                pass.draw_indexed_indirect(&self.draws, at);
            } else {
                pass.draw_indirect(&self.draws, at);
            }
        }
    }

    pub fn hidden(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> u32 {
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d hidden readback"),
            size: self.samples.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&self.samples, 0, &read, 0, read.size());
        queue.submit([encoder.finish()]);
        read.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let Ok(data) = read.slice(..).get_mapped_range() else {
            return 0;
        };
        let counts = data.as_chunks::<8>().0.iter();
        counts.filter(|c| u64::from_le_bytes(**c) == 0).count() as u32
    }
}

fn whole(buffer: &wgpu::Buffer, bytes: u64) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
        buffer,
        offset: 0,
        size: wgpu::BufferSize::new(bytes),
    })
}

impl Hidden {
    pub fn new(adapter: &wgpu::Adapter, device: &wgpu::Device) -> Hidden {
        let needs =
            wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::INDIRECT_EXECUTION;
        Hidden {
            supported: adapter.get_downlevel_capabilities().flags.contains(needs)
                && device.limits().max_storage_buffers_per_shader_stage >= 3,
            pipelines: None,
        }
    }

    pub fn supported(&self) -> bool {
        self.supported
    }

    fn pipelines(&mut self, device: &wgpu::Device, frame: &wgpu::BindGroupLayout) -> &Pipelines {
        self.pipelines.get_or_insert_with(|| {
            let shader = module(
                device,
                "scene3d hidden boxes",
                &[
                    COMMON,
                    &cascade_constants(),
                    &local_constants(device),
                    include_str!("frame.wgsl"),
                    include_str!("hidden.wgsl"),
                ],
            );
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("scene3d hidden boxes"),
                bind_group_layouts: &[Some(frame)],
                immediate_size: 0,
            });
            let boxes = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("scene3d hidden boxes"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("box_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<V3>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3],
                    })],
                },
                fragment: None,
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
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
            let words = format!("const WORDS: u32 = {WORDS}u;");
            let shader = module(
                device,
                "scene3d hidden draws",
                &[&words, include_str!("hidden_args.wgsl")],
            );
            let drop = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("scene3d hidden draws"),
                layout: None,
                module: &shader,
                entry_point: Some("drop_hidden"),
                compilation_options: Default::default(),
                cache: None,
            });
            let faces = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("scene3d hidden faces"),
                size: size_of_val(&BOX) as u64,
                usage: wgpu::BufferUsages::INDEX,
                mapped_at_creation: true,
            });
            faces
                .slice(..)
                .get_mapped_range_mut()
                .expect("mapped at creation")
                .copy_from_slice(bytemuck::cast_slice(&BOX));
            faces.unmap();
            Pipelines { boxes, drop, faces }
        })
    }

    pub fn ask(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        frame: &wgpu::BindGroupLayout,
        questions: &[([V3; 8], &[Span])],
    ) -> Asked {
        let mut first = Vec::with_capacity(questions.len());
        let (mut args, mut asked) = (Vec::<[u32; WORDS]>::new(), Vec::<u32>::new());
        for (question, (_, spans)) in questions.iter().enumerate() {
            first.push(args.len() as u32);
            for span in *spans {
                args.push([span.range.len() as u32, 1, span.range.start, 0, 0]);
                asked.push(question as u32);
            }
        }
        let corners: Vec<[V3; 8]> = questions.iter().map(|(corners, _)| *corners).collect();
        let storage = wgpu::BufferUsages::STORAGE;
        let made = |label, bytes: &[u8], usage| buffer_with(device, queue, label, bytes, usage);
        let samples = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene3d hidden samples"),
            size: (questions.len() * size_of::<u64>()) as u64,
            usage: storage | wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let slots = args.len() as u32;
        let asked = made(
            "scene3d hidden asked",
            bytemuck::cast_slice(&asked),
            storage,
        );
        let draws = made(
            "scene3d hidden args",
            bytemuck::cast_slice(&args),
            storage | wgpu::BufferUsages::INDIRECT,
        );
        let layout = self.pipelines(device, frame).drop.get_bind_group_layout(0);
        let group = bind(
            device,
            &layout,
            &[
                (0, whole(&samples, samples.size())),
                (1, whole(&asked, slots as u64 * size_of::<u32>() as u64)),
                (2, whole(&draws, slots as u64 * SLOT)),
            ],
        );
        Asked {
            corners: made(
                "scene3d hidden corners",
                bytemuck::cast_slice(&corners),
                wgpu::BufferUsages::VERTEX,
            ),
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("scene3d hidden"),
                ty: wgpu::QueryType::Occlusion,
                count: questions.len() as u32,
            }),
            samples,
            draws,
            group,
            boxes: questions.len() as u32,
            slots,
            first,
        }
    }

    pub fn test(&self, pass: &mut wgpu::RenderPass, asked: &Asked) {
        let Some(pipelines) = &self.pipelines else {
            return;
        };
        pass.set_pipeline(&pipelines.boxes);
        pass.set_vertex_buffer(0, asked.corners.slice(..));
        pass.set_index_buffer(pipelines.faces.slice(..), wgpu::IndexFormat::Uint32);
        for question in 0..asked.boxes {
            pass.begin_occlusion_query(question);
            pass.draw_indexed(0..BOX.len() as u32, question as i32 * 8, 0..1);
            pass.end_occlusion_query();
        }
    }

    pub fn settle(&self, encoder: &mut wgpu::CommandEncoder, timing: PassTiming, asked: &Asked) {
        let Some(pipelines) = &self.pipelines else {
            return;
        };
        encoder.resolve_query_set(&asked.queries, 0..asked.boxes, &asked.samples, 0);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("scene3d hidden draws"),
            timestamp_writes: timing.compute(),
        });
        pass.set_pipeline(&pipelines.drop);
        pass.set_bind_group(0, &asked.group, &[]);
        pass.dispatch_workgroups(asked.slots.div_ceil(64), 1, 1);
    }
}
