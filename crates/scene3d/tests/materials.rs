use glasswork_3d::{
    Camera, DEPTH_FORMAT, DepthTarget, Effects, Light, Lighting, Material, Pbr, Renderer3d, Scene,
    ScenePrepare, SceneStage, Style, Surface, Trace, Viewer,
};
use std::sync::Arc;

const SIZE: u32 = 96;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Kind {
    #[default]
    Matte,
    Mirror,
    Glow,
    Striped,
    Holed,
}

impl Material for Kind {
    fn pbr(&self) -> Pbr {
        let matte = Pbr {
            roughness: 1.0,
            specular: 0.0,
            ..Pbr::default()
        };
        match self {
            Kind::Mirror => Pbr {
                roughness: 0.05,
                metallic: 1.0,
                ..Pbr::default()
            },
            Kind::Glow => Pbr {
                emission: [0.9, 0.0, 0.0],
                ..matte
            },
            Kind::Holed => Pbr {
                alpha: glasswork_3d::AlphaMode::Mask { cutoff: 0.5 },
                ..matte
            },
            _ => matte,
        }
    }

    fn shader(&self) -> Option<&'static str> {
        match self {
            Kind::Striped => Some(
                "fn material(p: MaterialPoint) -> MaterialPoint {
                    var out = p;
                    out.colour = vec3(0.0);
                    out.emission = select(vec3(0.0), vec3(0.0, 0.6, 0.0), p.position.x > p.params.x + global(0u).x);
                    return out;
                }",
            ),
            Kind::Holed => Some(
                "fn material(p: MaterialPoint) -> MaterialPoint {
                    var out = p;
                    out.opacity = select(1.0, 0.0, length(p.position.xy) < 0.5);
                    return out;
                }",
            ),
            _ => None,
        }
    }

    fn shader_params(&self) -> [f32; 4] {
        [0.25, 0.0, 0.0, 0.0]
    }
}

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

fn plate(half: f32, z: f32, material: Kind) -> Surface<Kind> {
    let [a, b, c, d] = [
        [-half, -half, z],
        [half, -half, z],
        [half, half, z],
        [-half, half, z],
    ];
    Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![[0.0, 0.0, 1.0]; 6],
        colour: [0.8; 3],
        material,
        ..Default::default()
    }
}

fn wall(y: f32, height: f32, material: Kind) -> Surface<Kind> {
    let [a, b, c, d] = [
        [-1.0, y, 0.0],
        [1.0, y, 0.0],
        [1.0, y, height],
        [-1.0, y, height],
    ];
    Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![[0.0, -1.0, 0.0]; 6],
        colour: [0.0; 3],
        material,
        ..Default::default()
    }
}

fn viewer(surfaces: Vec<Surface<Kind>>, pitch: f32, effects: Effects) -> Viewer<Kind> {
    let scene = Scene {
        surfaces,
        radius: 1.8,
        ..Default::default()
    };
    let mut lighting = Lighting {
        follow: false,
        ..Lighting::STUDIO
    };
    lighting.key = Light {
        azimuth: 0.0,
        elevation: 1.2,
        intensity: 1.0,
        ..Light::KEY
    };
    lighting.fill.intensity = 0.0;
    Viewer::new(
        Arc::new(scene),
        Camera {
            pitch,
            yaw: 0.0,
            ..Camera::default()
        },
    )
    .style(Style {
        lighting,
        ..Style::default()
    })
    .effects(effects)
}

fn image(gpu: &mut Gpu, viewer: &Viewer<Kind>) -> Vec<[i32; 3]> {
    let bytes = gpu.renderer.render_rgba(viewer, SIZE, SIZE).unwrap();
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| [p[0] as i32, p[1] as i32, p[2] as i32])
        .collect()
}

fn count(image: &[[i32; 3]], test: impl Fn(&[i32; 3]) -> bool) -> usize {
    image.iter().filter(|p| test(p)).count()
}

const DOWN: f32 = 1.5699;
const SHADOWS: Effects = Effects {
    shadows: true,
    ..Effects::NONE
};

#[test]
fn a_material_shader_changes_the_surface_and_reads_its_params_and_the_globals() {
    let mut gpu = gpu();
    let base = viewer(vec![plate(1.0, 0.0, Kind::Striped)], DOWN, Effects::NONE);
    let green = |image: &[[i32; 3]]| count(image, |p| p[1] > p[0] + 60);
    let narrow = green(&image(&mut gpu, &base));
    let shifted = green(&image(
        &mut gpu,
        &base
            .clone()
            .globals([[-0.75, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]]),
    ));
    assert!(narrow > 100, "{narrow}");
    let ratio = shifted as f32 / narrow as f32;
    assert!(
        (ratio - 2.0).abs() < 0.15,
        "0.75 wide against 1.5 wide: {ratio}"
    );
}

#[test]
fn a_hole_cut_by_a_material_shader_lets_light_through_its_shadow() {
    let mut gpu = gpu();
    let dark = |gpu: &mut Gpu, material| {
        let surfaces = vec![plate(3.0, 0.0, Kind::Matte), plate(1.0, 0.8, material)];
        let with = image(gpu, &viewer(surfaces.clone(), DOWN, SHADOWS));
        let without = image(gpu, &viewer(surfaces, DOWN, Effects::NONE));
        with.iter()
            .zip(&without)
            .filter(|(a, b)| b[0] - a[0] > 25)
            .count()
    };
    let (solid, holed) = (dark(&mut gpu, Kind::Matte), dark(&mut gpu, Kind::Holed));
    assert!(
        solid > 40 && holed > solid,
        "the shaded floor shows through the hole: {solid} {holed}"
    );
}

#[test]
fn a_material_shader_is_refused_by_the_path_tracer_with_a_reason() {
    let traced =
        viewer(vec![plate(1.0, 0.0, Kind::Striped)], DOWN, Effects::NONE).trace(Some(Trace {
            samples: 1,
            bounces: 1,
            per_frame: 1,
        }));
    assert_eq!(
        traced.unsupported(),
        Some("material shaders do not support tracing preview")
    );
}

#[test]
fn a_mirror_floor_shows_the_glowing_wall_behind_it_like_the_path_tracer_does() {
    let mut gpu = gpu();
    let surfaces = vec![plate(3.0, 0.0, Kind::Mirror), wall(0.6, 0.7, Kind::Glow)];
    let effects = Effects {
        reflections: true,
        ..Effects::NONE
    };
    for ortho in [false, true] {
        let camera = Camera {
            pitch: 0.5,
            yaw: 0.0,
            ortho,
            ..Camera::default()
        };
        let on = viewer(surfaces.clone(), 0.5, effects).camera_at(camera);
        let red = |image: &[[i32; 3]]| count(image, |p| p[0] > 120 && p[1] < p[0] / 2);
        let with = image(&mut gpu, &on);
        let without = red(&image(
            &mut gpu,
            &viewer(surfaces.clone(), 0.5, Effects::NONE).camera_at(camera),
        ));
        assert!(
            red(&with) as f32 > without as f32 * 1.6,
            "{} against {without}",
            red(&with)
        );
        if gpu.renderer.traces() {
            let truth = image(
                &mut gpu,
                &on.trace(Some(Trace {
                    samples: 64,
                    bounces: 3,
                    per_frame: 16,
                })),
            );
            let (seen, real) = (red(&with) as f32, red(&truth) as f32);
            println!(
                "ortho {ortho}: red pixels {seen}, traced {real}, without reflections {without}"
            );
            assert!(
                (seen / real - 1.0).abs() < 0.15,
                "ortho {ortho}: realtime {seen} against traced {real}"
            );
        }
    }
}

#[test]
fn a_glowing_edge_just_above_a_mirror_is_reflected_once_with_the_gap_left_clear() {
    let mut gpu = gpu();
    let raised = |mut surface: Surface<Kind>, by: f32| {
        for p in &mut surface.positions {
            p[2] += by;
        }
        surface
    };
    let (gap, edge) = (0.03, 0.02);
    let surfaces = vec![
        plate(3.0, 0.0, Kind::Mirror),
        raised(wall(0.0, edge, Kind::Glow), gap),
        raised(wall(0.0, 0.5, Kind::Matte), gap + edge),
    ];
    let effects = Effects {
        reflections: true,
        ..Effects::NONE
    };
    for ortho in [false, true] {
        for (width, height) in [(1280, 720), (1920, 1080)] {
            for pitch in [0.15, 0.3, 0.5] {
                let camera = Camera {
                    pitch,
                    yaw: 0.3,
                    ortho,
                    ..Camera::default()
                };
                let mut red = |effects| {
                    let viewer = viewer(surfaces.clone(), pitch, effects).camera_at(camera);
                    let bytes = gpu.renderer.render_rgba(&viewer, width, height).unwrap();
                    let pixels = bytes.as_chunks::<4>().0;
                    let lit = |p: &[u8; 4]| p[0] > 70 && p[1] < p[0] / 2;
                    let columns: Vec<Vec<bool>> = (0..width as usize)
                        .map(|x| {
                            let column = pixels.iter().skip(x).step_by(width as usize);
                            column.map(lit).collect()
                        })
                        .collect();
                    let count = |c: &Vec<bool>| c.iter().filter(|on| **on).count();
                    let runs = |c: &Vec<bool>| c.windows(2).filter(|w| w[0] != w[1]).count() / 2;
                    let area: usize = columns.iter().map(count).sum();
                    let crossed = columns.iter().filter(|c| count(c) > 0).count();
                    let broken = columns.iter().filter(|c| runs(c) > 2).count();
                    (area, crossed, broken)
                };
                let (edge, columns, _) = red(Effects::NONE);
                let (both, _, broken) = red(effects);
                let mirrored = both - edge;
                let case = format!("{width}x{height} pitch {pitch} ortho {ortho}");
                let (ray_step, surface_slope) = (1, 1);
                assert!(
                    mirrored.abs_diff(edge) <= columns * (ray_step + surface_slope),
                    "{case}: {mirrored} mirrored pixels for an edge of {edge} over {columns} columns"
                );
                assert!(
                    broken * 100 <= columns,
                    "{case}: the mirrored edge is broken up in {broken} of {columns} columns"
                );
            }
        }
    }
}

#[test]
fn a_matte_scene_is_unchanged_by_reflections() {
    let mut gpu = gpu();
    let surfaces = vec![plate(3.0, 0.0, Kind::Matte), wall(0.6, 0.7, Kind::Glow)];
    let on = image(
        &mut gpu,
        &viewer(
            surfaces.clone(),
            0.5,
            Effects {
                reflections: true,
                ..Effects::NONE
            },
        ),
    );
    let off = image(&mut gpu, &viewer(surfaces, 0.5, Effects::NONE));
    assert!(
        on.iter()
            .zip(&off)
            .all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() <= 1))
    );
}

#[test]
fn a_shadow_keeps_its_shape_when_the_floor_is_two_hundred_times_larger() {
    let mut gpu = gpu();
    let mut dark = |half, ortho| {
        let make = |effects| {
            let camera = Camera {
                pitch: 0.9,
                yaw: 0.0,
                ortho,
                ..Camera::default()
            };
            viewer(
                vec![plate(half, 0.0, Kind::Matte), plate(0.3, 0.5, Kind::Matte)],
                0.9,
                effects,
            )
            .camera_at(camera)
        };
        let (with, without) = (
            image(&mut gpu, &make(SHADOWS)),
            image(&mut gpu, &make(Effects::NONE)),
        );
        with.iter()
            .zip(&without)
            .filter(|(a, b)| b[0] - a[0] > 25)
            .count() as f32
    };
    for ortho in [false, true] {
        let (small, large) = (dark(2.0, ortho), dark(400.0, ortho));
        println!("ortho {ortho}: shadow pixels {small} and {large}");
        assert!(
            small > 40.0 && (large / small - 1.0).abs() < 0.2,
            "ortho {ortho}: small {small}, large {large}"
        );
    }
}

struct Caster {
    pipeline: wgpu::RenderPipeline,
    matrix: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Caster {
    fn new(device: &wgpu::Device) -> Caster {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(
                "@group(0) @binding(0) var<uniform> light: mat4x4<f32>;
                @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
                    var p = array<vec2<f32>, 3>(vec2(-0.6, -0.6), vec2(0.6, -0.6), vec2(0.0, 0.6));
                    return light * vec4(p[i], 1.0, 1.0);
                }"
                .into(),
            ),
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
            fragment: None,
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let matrix = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: matrix.as_entire_binding(),
            }],
        });
        Caster {
            pipeline,
            matrix,
            group,
        }
    }
}

impl SceneStage for Caster {
    fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        Some(([-0.6, -0.6, 1.0], [0.6, 0.6, 1.0]))
    }

    fn prepare(&mut self, context: &ScenePrepare) {
        if let Some(matrix) = context.shadow_view_proj.first() {
            let bytes: Vec<u8> = matrix
                .iter()
                .flatten()
                .flat_map(|v| v.to_ne_bytes())
                .collect();
            context.queue.write_buffer(&self.matrix, 0, &bytes);
        }
    }

    fn draw_depth(&self, pass: &mut wgpu::RenderPass<'_>, target: DepthTarget) {
        if target == DepthTarget::Shadow(0) {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn draw(&self, _pass: &mut wgpu::RenderPass<'_>) {}
}

#[test]
fn custom_geometry_casts_a_shadow_on_the_scene() {
    let mut gpu = gpu();
    let floor = viewer(vec![plate(1.2, 0.0, Kind::Matte)], DOWN, SHADOWS);
    let before = image(&mut gpu, &floor);
    gpu.renderer
        .stages_mut()
        .scene
        .push(Box::new(Caster::new(&gpu.device)));
    let after = image(&mut gpu, &floor);
    let dark = before
        .iter()
        .zip(&after)
        .filter(|(a, b)| a[0] - b[0] > 25)
        .count();
    let lit = count(&before, |p| p[0] > 100);
    let share = dark as f32 / lit as f32;
    assert!(
        (share - 0.72 / 5.76).abs() < 0.05,
        "the triangle shades {share} of the floor"
    );
}
