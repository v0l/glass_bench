use super::gpu::{DEPTH, SAMPLES};
use super::pass::{ADD, COMMON, HDR, PassTiming, Shape, attachment, bind, module, texture};
use wgpu::BindingResource::TextureView;

const WEIGHT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

pub(super) const LAID: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::One,
    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
    operation: wgpu::BlendOperation::Add,
};

const GATHERED: wgpu::BlendState = wgpu::BlendState {
    color: ADD.color,
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

pub(super) fn gathering() -> [Option<wgpu::ColorTargetState>; 2] {
    [HDR, WEIGHT].map(|format| {
        Some(wgpu::ColorTargetState {
            format,
            blend: Some(GATHERED),
            write_mask: wgpu::ColorWrites::ALL,
        })
    })
}

struct Layer {
    drawn: wgpu::TextureView,
    resolved: Option<wgpu::TextureView>,
}

pub(super) struct FringeTargets {
    layers: [Layer; 2],
    group: wgpu::BindGroup,
}

pub(super) struct Fringe {
    lay: wgpu::RenderPipeline,
    per_sample: bool,
}

impl Fringe {
    pub(super) fn new(device: &wgpu::Device, per_sample: bool) -> Fringe {
        let (reader, entry) = if per_sample {
            (include_str!("fringe_sample.wgsl"), "fringe_sample_fragment")
        } else {
            (include_str!("fringe_pixel.wgsl"), "fringe_pixel_fragment")
        };
        let parts = [COMMON, include_str!("fringe.wgsl"), reader];
        let shader = module(device, "scene3d fringe", &parts);
        let lay = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(entry),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("fullscreen_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: HDR,
                    blend: Some(wgpu::BlendState {
                        color: LAID,
                        alpha: LAID,
                    }),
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
        Fringe { lay, per_sample }
    }

    pub(super) fn targets(&self, device: &wgpu::Device, size: [u32; 2]) -> FringeTargets {
        let layer = |label, format| {
            let flat = Shape::flat(size, format);
            let shape = Shape {
                samples: SAMPLES,
                ..Shape::flat(size, format)
            };
            let (drawn, resolved) = if self.per_sample {
                (attachment(device, label, shape), None)
            } else {
                let only = wgpu::TextureUsages::RENDER_ATTACHMENT;
                let single = attachment(device, label, flat);
                (texture(device, label, shape, only), Some(single))
            };
            Layer {
                drawn: drawn.create_view(&Default::default()),
                resolved: resolved.map(|t| t.create_view(&Default::default())),
            }
        };
        let layers = [
            layer("scene3d fringe", HDR),
            layer("scene3d fringe weight", WEIGHT),
        ];
        let read = |i: usize| {
            let view = layers[i].resolved.as_ref().unwrap_or(&layers[i].drawn);
            (i as u32, TextureView(view))
        };
        let layout = self.lay.get_bind_group_layout(0);
        let group = bind(device, &layout, &[read(0), read(1)]);
        FringeTargets { layers, group }
    }

    pub(super) fn lay(&self, pass: &mut wgpu::RenderPass, targets: &FringeTargets) {
        pass.set_pipeline(&self.lay);
        pass.set_bind_group(0, &targets.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl FringeTargets {
    pub(super) fn gather<'a>(
        &self,
        encoder: &'a mut wgpu::CommandEncoder,
        timing: PassTiming,
        depth: &wgpu::TextureView,
    ) -> wgpu::RenderPass<'a> {
        let colours = self.layers.each_ref().map(|layer| {
            let store = if layer.resolved.is_some() {
                wgpu::StoreOp::Discard
            } else {
                wgpu::StoreOp::Store
            };
            Some(wgpu::RenderPassColorAttachment {
                view: &layer.drawn,
                depth_slice: None,
                resolve_target: layer.resolved.as_ref(),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store,
                },
            })
        });
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene3d fringe"),
            color_attachments: &colours,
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
}
