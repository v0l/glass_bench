use super::*;
use crate::pass::BUILT;

const HARDWARE_RAY_QUERY_ONLY: &str = "trace_query.wgsl";
const NEEDS_SAMPLE_SHADING: &str = "fringe_sample.wgsl";
const NEEDS_COMPUTE: [&str; 6] = [
    "deform.wgsl",
    "hidden.wgsl",
    "hidden_args.wgsl",
    "present.wgsl",
    "trace.wgsl",
    "trace_bvh.wgsl",
];

fn gl_renderer() -> Renderer3d {
    let _ = env_logger::builder().try_init();
    let mut wanted = wgpu::InstanceDescriptor::new_without_display_handle();
    wanted.backends = wgpu::Backends::GL;
    wanted
        .flags
        .remove(wgpu::InstanceFlags::VALIDATION_INDIRECT_CALL);
    let instance = wgpu::Instance::new(wanted);
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("a GL adapter, Mesa software GL counts");
    assert_eq!(adapter.get_info().backend, wgpu::Backend::Gl);
    assert!(
        !adapter
            .features()
            .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
    );
    let limits = wgpu::DeviceDescriptor {
        required_limits: adapter.limits(),
        ..Default::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&limits)).expect("a GL device");
    Renderer3d::new(&adapter, &device, &queue)
}

fn card(z: f32, material: ModelMaterial) -> Surface<ModelMaterial> {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let picked = [0, 1, 2, 0, 2, 3].map(|i| corners[i]);
    Surface {
        positions: picked.map(|(x, y): (f32, f32)| [x, y, z]).to_vec(),
        normals: vec![[0.0, 0.0, 1.0]; 6],
        uvs: picked.map(|(x, y)| [x * 0.5 + 0.5, 0.5 - y * 0.5]).to_vec(),
        colour: [0.8, 0.5, 0.3],
        texture: Some(0),
        material,
        ..Default::default()
    }
}

fn every_kind_of_surface() -> Viewer<ModelMaterial> {
    let finished = |finish| ModelMaterial {
        finish,
        ..Default::default()
    };
    let blended = ModelMaterial {
        pbr: Pbr {
            alpha: AlphaMode::Blend,
            ..Default::default()
        },
        ..finished(Finish::HAIR)
    };
    let scene = Scene {
        surfaces: vec![
            card(0.0, finished(Finish::SKIN)),
            card(0.2, finished(Finish::EYE)),
            card(0.4, blended),
            card(0.6, finished(Finish::Plain)),
        ],
        images: vec![Image {
            width: 1,
            height: 1,
            rgba: vec![255; 4],
        }],
        radius: 1.6,
        ..Default::default()
    };
    let faded = Look {
        opacity: 0.5,
        ..Look::default()
    };
    let looks = vec![Look::default(), Look::default(), Look::default(), faded];
    Viewer::new(Arc::new(scene), Camera::default()).looks(looks)
}

fn opaque_surface() -> Viewer<ModelMaterial> {
    let scene = Scene {
        surfaces: vec![Surface {
            texture: None,
            ..card(0.0, ModelMaterial::default())
        }],
        radius: 1.6,
        ..Default::default()
    };
    Viewer::new(Arc::new(scene), Camera::default())
}

#[test]
fn every_scene3d_shader_builds_and_draws_on_gl() {
    BUILT.with_borrow_mut(Vec::clear);
    let mut renderer = gl_renderer();
    let base = every_kind_of_surface();
    if let Some(reason) = renderer.unsupported() {
        assert_eq!(reason, MISBOUND_GL);
        assert_eq!(renderer.render_rgba(&base, 96, 96).err(), Some(reason));
        return;
    }
    let everything = Effects {
        reflections: true,
        contact_shadows: 0.5,
        fill_shadows: true,
        aperture: 0.5,
        supersample: 2,
        ..Effects::ULTRA
    };
    let culled = Culling {
        prepass: When::Always,
        occlusion: When::Always,
        ..Culling::default()
    };
    let viewers = [
        base.clone().effects(Effects::NONE),
        base.clone().effects(Effects::LOW),
        base.clone().effects(everything).culling(culled),
        base.clone()
            .environment(Some(EnvironmentLight::new(Arc::new(Environment::studio())))),
        base.clone().mode(RenderMode::Wireframe),
    ];
    for viewer in viewers {
        for _ in 0..2 {
            let pixels = renderer.render_rgba(&viewer, 96, 96).unwrap();
            let corner = &pixels[..4];
            assert!(pixels.chunks(4).any(|p| p != corner), "nothing was drawn");
        }
    }
    let traced = opaque_surface().trace(Some(Trace {
        samples: 2,
        bounces: 2,
        per_frame: 1,
    }));
    let refusal = renderer.render_rgba(&traced, 96, 96).err();
    let wanted = (!renderer.traces()).then_some("this device cannot trace");
    assert_eq!(refusal, wanted);
    crate::rig_gpu_tests::draw_a_bent_rig(&mut renderer);
    crate::finish_tests::hair_ignores_card_order(&mut renderer);
    crate::blend_order_tests::glass_without_uvs_looks_like_glass_with_them(&mut renderer);
    crate::blend_order_tests::glass_ignores_triangle_order(&mut renderer);
    crate::cull_tests::each_of_many_batches_keeps_its_own_look(&mut renderer);
    let built = BUILT.with_borrow(Vec::clone);
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut missing: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "wgsl"))
        .filter(|path| {
            let text = std::fs::read_to_string(path).unwrap();
            !built.iter().any(|source| source.contains(&text))
        })
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    missing.sort();
    let mut unbuildable = vec![HARDWARE_RAY_QUERY_ONLY, NEEDS_SAMPLE_SHADING];
    if !renderer.traces() {
        unbuildable.extend(NEEDS_COMPUTE);
    }
    unbuildable.sort();
    assert_eq!(missing, unbuildable);
}
