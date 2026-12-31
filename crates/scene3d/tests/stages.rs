use glasswork_3d::{
    Camera, DEPTH_FORMAT, Effects, NeutralToneMap, RenderMode, Renderer3d, SCENE_FORMAT,
    SCENE_SAMPLES, Scene, ScenePrepare, SceneStage, ShaderStage, Stage, StageContext, StageView,
    Surface, Viewer,
};
use std::sync::{Arc, Mutex};

const SIZE: u32 = 64;
const SWAP: &str =
    "fn stage(uv: vec2<f32>, px: vec2<f32>) -> vec4<f32> { return colour_at(uv).bgra; }";
const SCALE: &str = "fn stage(uv: vec2<f32>, px: vec2<f32>) -> vec4<f32> { let c = colour_at(uv); return vec4(c.rgb * params[0].x, c.a); }";
const ADD: &str = "fn stage(uv: vec2<f32>, px: vec2<f32>) -> vec4<f32> { let c = colour_at(uv); return vec4(c.rgb + params[0].x, c.a); }";

struct Gpu {
    device: wgpu::Device,
    renderer: Renderer3d,
}

fn gpu() -> Gpu {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .unwrap();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let renderer = Renderer3d::new(&adapter, &device, &queue);
    Gpu { device, renderer }
}

#[test]
fn every_pass_is_marked_once_it_is_recorded() {
    let mut gpu = gpu();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let labels = seen.clone();
    gpu.renderer.mark_passes(Some(Arc::new(move |_, label| {
        labels.lock().unwrap().push(label);
    })));
    let mut marked = |effects| {
        let viewer = plate(1.0).effects(effects);
        gpu.renderer.render_rgba(&viewer, SIZE, SIZE).unwrap();
        std::mem::take(&mut *seen.lock().unwrap())
    };
    assert_eq!(
        marked(Effects::NONE),
        ["start", "depth prepass", "scene", "resolve", "tone"]
    );
    let all = marked(Effects::HIGH.focused(0.1, 1.0));
    for label in [
        "shadow maps",
        "surface depth",
        "screen shadows and occlusion",
        "surface buffers",
        "reflections",
        "focus",
        "bloom",
    ] {
        assert!(all.contains(&label), "no {label} in {all:?}");
    }
    gpu.renderer.mark_passes(None);
    let viewer = plate(1.0);
    gpu.renderer.render_rgba(&viewer, SIZE, SIZE).unwrap();
    assert!(seen.lock().unwrap().is_empty());
}

fn plate(half: f32) -> Viewer {
    let [a, b, c, d] = [
        [-half, -half, 0.0],
        [half, -half, 0.0],
        [half, half, 0.0],
        [-half, half, 0.0],
    ];
    let surface = Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![[0.0, 0.0, 1.0]; 6],
        colour: [0.8, 0.4, 0.2],
        ..Default::default()
    };
    let scene = Scene {
        surfaces: vec![surface],
        radius: 1.5,
        ..Default::default()
    };
    let camera = Camera {
        pitch: 1.5699,
        yaw: 0.0,
        ..Camera::default()
    };
    Viewer::new(Arc::new(scene), camera).effects(Effects::NONE)
}

fn middle(gpu: &mut Gpu, viewer: &Viewer) -> [i32; 3] {
    pixel(gpu, viewer, SIZE / 2, SIZE / 2)
}

fn pixel(gpu: &mut Gpu, viewer: &Viewer, x: u32, y: u32) -> [i32; 3] {
    let image = gpu.renderer.render_rgba(viewer, SIZE, SIZE).unwrap();
    let at = ((y * SIZE + x) * 4) as usize;
    [0, 1, 2].map(|k| image[at + k] as i32)
}

fn close(a: [i32; 3], b: [i32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= 2)
}

#[test]
fn a_shader_stage_runs_before_or_after_tone_mapping() {
    let mut gpu = gpu();
    let viewer = plate(4.0);
    let [r, g, b] = middle(&mut gpu, &viewer);
    assert!(r > b + 40);
    let stage = ShaderStage::new(&gpu.device, "swap", SWAP, &[]);
    gpu.renderer.stages_mut().display.push(Box::new(stage));
    assert!(close(middle(&mut gpu, &viewer), [b, g, r]), "display swap");
    let stage = ShaderStage::new(&gpu.device, "swap", SWAP, &[]);
    gpu.renderer.stages_mut().hdr.push(Box::new(stage));
    assert!(close(middle(&mut gpu, &viewer), [r, g, b]), "swapped twice");
    gpu.renderer.stages_mut().display.clear();
    assert!(close(middle(&mut gpu, &viewer), [b, g, r]), "hdr swap");
}

#[test]
fn stages_run_in_the_order_of_the_list_for_every_chain_length() {
    let mut gpu = gpu();
    let viewer = plate(4.0);
    let start = middle(&mut gpu, &viewer)[2] as f32 / 255.0;
    for order in [
        vec![],
        vec!['h'],
        vec!['h', 'a'],
        vec!['a', 'h'],
        vec!['h', 'a', 'h'],
        vec!['a', 'h', 'a', 'h'],
    ] {
        let mut expected = start;
        let display = &mut gpu.renderer.stages_mut().display;
        display.clear();
        for step in &order {
            let (code, value) = if *step == 'h' {
                (SCALE, 0.5)
            } else {
                (ADD, 0.2)
            };
            expected = if *step == 'h' {
                expected * 0.5
            } else {
                expected + 0.2
            };
            display.push(Box::new(ShaderStage::new(
                &gpu.device,
                "step",
                code,
                &[[value, 0.0, 0.0, 0.0]],
            )));
        }
        let got = middle(&mut gpu, &viewer)[2] as f32 / 255.0;
        assert!(
            (got - expected.min(1.0)).abs() < 0.015,
            "{order:?}: {got} against {expected}"
        );
    }
}

#[test]
fn a_shared_stage_can_be_changed_between_frames() {
    let mut gpu = gpu();
    let viewer = plate(4.0);
    let before = middle(&mut gpu, &viewer);
    let stage = Arc::new(Mutex::new(ShaderStage::new(
        &gpu.device,
        "scale",
        SCALE,
        &[[1.0; 4]],
    )));
    gpu.renderer
        .stages_mut()
        .display
        .push(Box::new(stage.clone()));
    assert!(close(middle(&mut gpu, &viewer), before));
    stage.lock().unwrap().params_mut()[0][0] = 0.0;
    assert_eq!(middle(&mut gpu, &viewer), [0, 0, 0]);
}

#[test]
fn a_depth_stage_reads_distance_and_world_position_in_both_projections() {
    let code = "fn stage(uv: vec2<f32>, px: vec2<f32>) -> vec4<f32> {
        if !has_surface(px) { return vec4(0.0, 0.0, 1.0, 1.0); }
        let p = world_position(px);
        return vec4(0.5 + p.x, 0.5 + p.y, abs(p.z) * 10.0, 1.0);
    }";
    let mut gpu = gpu();
    let stage = ShaderStage::new(&gpu.device, "depth", code, &[]).with_depth();
    gpu.renderer.stages_mut().display.push(Box::new(stage));
    for ortho in [false, true] {
        let viewer = plate(0.5);
        let viewer = viewer.clone().camera_at(Camera {
            ortho,
            ..viewer.camera()
        });
        let (a, b) = (
            pixel(&mut gpu, &viewer, 31, 31),
            pixel(&mut gpu, &viewer, 32, 32),
        );
        assert!(
            a[0] < b[0] && a[1] > b[1],
            "ortho {ortho}: x grows right and y grows up: {a:?} {b:?}"
        );
        let centre = [0, 1, 2].map(|k| (a[k] + b[k]) / 2);
        assert!(close(centre, [128, 128, 0]), "ortho {ortho}: {centre:?}");
        assert_eq!(
            pixel(&mut gpu, &viewer, 2, 2),
            [0, 0, 255],
            "ortho {ortho}: no surface in the corner"
        );
    }
}

struct Flat;

impl Stage for Flat {
    fn render(&mut self, context: &mut StageContext) {
        let load = wgpu::LoadOp::Clear(wgpu::Color {
            r: 0.0,
            g: 1.0,
            b: 0.0,
            a: 1.0,
        });
        context
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: context.output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
    }
}

#[test]
fn the_tone_map_and_the_bloom_can_be_replaced_or_removed() {
    let mut gpu = gpu();
    let viewer = plate(4.0).effects(Effects {
        bloom: 1.0,
        ..Effects::NONE
    });
    let before = middle(&mut gpu, &viewer);
    gpu.renderer.stages_mut().tone = Box::new(Flat);
    assert_eq!(middle(&mut gpu, &viewer), [0, 255, 0]);
    gpu.renderer.stages_mut().tone = Box::new(NeutralToneMap::new(&gpu.device));
    gpu.renderer.stages_mut().hdr.clear();
    assert!(close(middle(&mut gpu, &viewer), before));
}

#[test]
fn debug_modes_skip_custom_stages() {
    let mut gpu = gpu();
    gpu.renderer.stages_mut().display.push(Box::new(Flat));
    let viewer = plate(4.0).mode(RenderMode::Normals);
    assert!(close(middle(&mut gpu, &viewer), [128, 128, 255]));
}

struct Triangle {
    pipeline: wgpu::RenderPipeline,
    view: wgpu::Buffer,
    group: wgpu::BindGroup,
    height: f32,
}

impl Triangle {
    fn new(device: &wgpu::Device, height: f32) -> Triangle {
        let code = format!(
            "@group(0) @binding(0) var<uniform> view_proj: mat4x4<f32>;
            @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {{
                var p = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(0.0, 1.0));
                return view_proj * vec4(p[i], {height:.3}, 1.0);
            }}
            @fragment fn fs() -> @location(0) vec4<f32> {{ return vec4(0.0, 0.0, 0.7, 1.0); }}"
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                targets: &[Some(SCENE_FORMAT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: SCENE_SAMPLES,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: std::mem::size_of::<StageView>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            }],
        });
        Triangle {
            pipeline,
            view,
            group,
            height,
        }
    }
}

impl SceneStage for Triangle {
    fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        Some(([-1.0, -1.0, self.height], [1.0, 1.0, self.height]))
    }

    fn prepare(&mut self, context: &ScenePrepare) {
        context
            .queue
            .write_buffer(&self.view, 0, context.view.as_bytes());
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[test]
fn custom_geometry_shares_depth_with_the_scene() {
    let mut gpu = gpu();
    let viewer = plate(4.0);
    let before = middle(&mut gpu, &viewer);
    let above = Triangle::new(&gpu.device, 1.0);
    gpu.renderer.stages_mut().scene.push(Box::new(above));
    let [r, _, b] = middle(&mut gpu, &viewer);
    assert!(b > 150 && r < 60, "in front of the plate: {r} {b}");
    let below = Triangle::new(&gpu.device, -1.0);
    gpu.renderer.stages_mut().scene = vec![Box::new(below)];
    assert!(close(middle(&mut gpu, &viewer), before), "behind the plate");
}
