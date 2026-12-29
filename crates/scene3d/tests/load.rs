use glasswork_3d::{
    AlphaMode, Camera, Effects, Finish, LoadOptions, Material, Mixer, Model, Playback, Pose,
    Renderer3d, SpringSim, Viewer,
};
use serde_json::{Value, json};
use std::sync::Arc;

const SKIN: &[u8] = include_bytes!("fixtures/SimpleSkin.gltf");
const CUBE: &[u8] = include_bytes!("fixtures/AnimatedMorphCube.glb");
const HEADER: usize = 12;
const CHUNK: usize = 8;

fn load(bytes: &[u8]) -> Model {
    Model::load(bytes, LoadOptions::default()).unwrap()
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-3)
}

fn edited(glb: &[u8], edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let length = u32::from_le_bytes(glb[HEADER..HEADER + 4].try_into().unwrap()) as usize;
    let start = HEADER + CHUNK;
    let mut document: Value = serde_json::from_slice(&glb[start..start + length]).unwrap();
    edit(&mut document);
    let mut text = serde_json::to_vec(&document).unwrap();
    text.resize(text.len().next_multiple_of(4), b' ');
    let rest = &glb[start + length..];
    let mut out = glb[..8].to_vec();
    out.extend(((start + text.len() + rest.len()) as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend(rest);
    out
}

fn shape(model: &Model, pose: &Pose) -> Vec<[f32; 3]> {
    model.rig.solve(pose).shape(0).unwrap().0
}

fn at(model: &Model, seconds: f32) -> Pose {
    let mut mixer = Mixer::default();
    mixer.play(model.clips[0].clone(), Playback::default());
    mixer.advance(seconds);
    let mut pose = model.rig.rest();
    mixer.apply(&mut pose);
    pose
}

#[test]
fn a_skinned_gltf_stands_z_up_and_bends_with_its_clip() {
    let model = load(SKIN);
    assert_eq!(model.rig.joints(), 2);
    assert_eq!(model.clips.len(), 1);
    let (low, high) = model.bounds();
    assert!(near(low, [-0.5, 0.0, 0.0]), "{low:?}");
    assert!(near(high, [0.5, 0.0, 2.0]), "{high:?}");
    let still = shape(&model, &model.rig.rest());
    let bent = shape(&model, &at(&model, 1.0));
    let mut moved = 0;
    for (a, b) in still.iter().zip(&bent) {
        if a[2] == 0.0 {
            assert!(near(*a, *b), "the foot stays: {a:?} {b:?}");
        }
        moved += !near(*a, *b) as usize;
    }
    assert!(moved > 0);
    let top = bent.iter().map(|p| p[2]).fold(0.0, f32::max);
    assert!(top < 1.8, "a quarter turn lowers the top, got {top}");
}

#[test]
fn a_morph_glb_keeps_its_names_and_follows_its_weights() {
    let model = load(&edited(CUBE, |d| {
        d["meshes"][0]["extras"] = json!({"targetNames": ["thin", "angle"]});
    }));
    let names: Vec<_> = model.rig.morphs().iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["thin", "angle"]);
    let still = shape(&model, &model.rig.rest());
    let mut pose = model.rig.rest();
    assert!(pose.set_morph(&model.rig, "thin", 1.0));
    assert!(
        !still
            .iter()
            .zip(shape(&model, &pose))
            .all(|(a, b)| near(*a, b))
    );
    let middle = at(&model, model.clips[0].duration() * 0.5);
    assert!(middle.morphs.iter().any(|w| *w > 0.1), "{middle:?}");
}

#[test]
fn both_vrm_versions_fill_spring_chains_and_colliders_that_swing() {
    let with = |name: &str, extension: Value| {
        let mut document: Value = serde_json::from_slice(SKIN).unwrap();
        document["extensionsUsed"] = json!([name]);
        document["extensions"][name] = extension;
        load(&serde_json::to_vec(&document).unwrap())
    };
    let new = with(
        "VRMC_springBone",
        json!({
            "specVersion": "1.0",
            "colliders": [
                {"node": 0, "shape": {"sphere": {"radius": 0.1}}},
                {"node": 0, "shape": {"capsule": {"radius": 0.1, "tail": [0.0, 1.0, 0.0]}}}
            ],
            "colliderGroups": [{"colliders": [0, 1]}],
            "springs": [{"joints": [{"node": 1}, {"node": 2}], "colliderGroups": [0]}]
        }),
    );
    let old = with(
        "VRM",
        json!({"secondaryAnimation": {
            "colliderGroups": [{"node": 0, "colliders": [
                {"offset": {"x": 0.0, "y": 0.0, "z": 0.2}, "radius": 0.1}
            ]}],
            "boneGroups": [{"stiffiness": 0.8, "bones": [1], "colliderGroups": [0]}]
        }}),
    );
    for (model, links, colliders) in [(&new, 1, 2), (&old, 2, 1)] {
        assert!(model.notes.is_empty(), "{:?}", model.notes);
        let springs = model.rig.springs();
        assert_eq!(springs.chains.len(), 1);
        assert_eq!(springs.chains[0].links.len(), links);
        assert_eq!(springs.chains[0].colliders.len(), colliders);
        assert_eq!(springs.colliders.len(), colliders);
        let mut sim = SpringSim::new(&model.rig);
        sim.step(&mut model.rig.rest(), 0.016, false);
        let mut pose = model.rig.rest();
        pose.turn(&model.rig, 1, [0.0, 1.0, 0.0], 1.2);
        let rigid = shape(model, &pose);
        sim.step(&mut pose, 0.016, false);
        assert!(
            rigid
                .iter()
                .zip(shape(model, &pose))
                .any(|(a, b)| !near(*a, b))
        );
    }
}

#[test]
fn both_vrm_versions_give_the_same_names_and_face_the_camera() {
    let new = edited(CUBE, |d| {
        d["extensionsUsed"] = json!(["VRMC_vrm"]);
        d["extensions"]["VRMC_vrm"] = json!({
            "specVersion": "1.0",
            "humanoid": {"humanBones": {"head": {"node": 0}}},
            "expressions": {
                "preset": {"aa": {"morphTargetBinds": [{"node": 0, "index": 0, "weight": 0.5}]}},
                "custom": {"tilt": {"isBinary": true, "morphTargetBinds": [
                    {"node": 0, "index": 1, "weight": 1.0},
                    {"node": 0, "index": 99, "weight": 1.0}
                ]}}
            }
        });
    });
    let old = edited(CUBE, |d| {
        d["extensionsUsed"] = json!(["VRM"]);
        d["extensions"]["VRM"] = json!({
            "humanoid": {"humanBones": [{"bone": "head", "node": 0}]},
            "blendShapeMaster": {"blendShapeGroups": [
                {"name": "A", "presetName": "a", "binds": [{"mesh": 0, "index": 0, "weight": 50}]},
                {"name": "tilt", "presetName": "unknown", "isBinary": true,
                 "binds": [{"mesh": 0, "index": 1, "weight": 100}]}
            ]}
        });
    });
    let (new, old) = (load(&new), load(&old));
    for model in [&new, &old] {
        assert!(model.notes.is_empty(), "{:?}", model.notes);
        assert_eq!(model.bones["head"], 0);
        let mut pose = model.rig.rest();
        model.expression("aa").unwrap().apply(&mut pose, 0.5);
        assert_eq!(pose.morphs, [0.25, 0.0]);
        model.expression("tilt").unwrap().apply(&mut pose, 0.4);
        assert_eq!(pose.morphs, [0.25, 0.0]);
        model.expression("tilt").unwrap().apply(&mut pose, 0.6);
        assert_eq!(pose.morphs, [0.25, 1.0]);
    }
    let turned = |p: &[f32; 3]| [-p[0], -p[1], p[2]];
    let (a, b) = (&new.surfaces[0].positions, &old.surfaces[0].positions);
    assert!(a.iter().zip(b).all(|(a, b)| near(*a, turned(b))));
}

#[test]
fn a_node_constraint_makes_one_node_follow_another_and_a_circle_is_noted() {
    let following = |source: usize| {
        edited(CUBE, |d| {
            d["extensionsUsed"] = json!(["VRMC_node_constraint"]);
            let nodes = d["nodes"].as_array_mut().unwrap();
            nodes.push(json!({"name": "lead"}));
            nodes[0]["extensions"]["VRMC_node_constraint"] = json!({
                "specVersion": "1.0",
                "constraint": {"rotation": {"source": source}}
            });
        })
    };
    let model = load(&following(1));
    assert!(model.notes.is_empty(), "{:?}", model.notes);
    let mut pose = model.rig.rest();
    pose.turn(&model.rig, 1, [0.0, 0.0, 1.0], 0.5);
    let still = shape(&model, &model.rig.rest());
    assert!(
        !still
            .iter()
            .zip(shape(&model, &pose))
            .all(|(a, b)| near(*a, b))
    );
    assert_eq!(load(&following(0)).notes.len(), 1);
}

#[test]
fn a_broken_avatar_part_is_noted_and_the_model_still_loads() {
    let model = load(&edited(CUBE, |d| {
        d["extensionsUsed"] = json!(["VRMC_vrm"]);
        d["extensions"]["VRMC_vrm"] = json!({"humanoid": 4, "expressions": 4});
    }));
    assert_eq!(model.notes.len(), 2, "{:?}", model.notes);
    assert!(model.bones.is_empty() && model.expressions.is_empty());
    assert!(model.rig.triangles() > 0);
}

#[test]
fn a_file_that_lies_about_its_sizes_is_an_error_and_not_a_crash() {
    let lies: [fn(&mut Value); 5] = [
        |d| d["accessors"][0]["count"] = json!(1_000_000),
        |d| d["accessors"][0]["byteOffset"] = json!(1_000_000),
        |d| d["bufferViews"][0]["byteLength"] = json!(1_000_000),
        |d| d["nodes"][0]["children"] = json!([0]),
        |d| d["extensionsRequired"] = json!(["KHR_draco_mesh_compression"]),
    ];
    for (i, lie) in lies.into_iter().enumerate() {
        let made = Model::load(&edited(CUBE, lie), LoadOptions::default());
        assert!(made.is_err(), "lie {i} was believed");
    }
    for cut in [0, 3, 11, 40, CUBE.len() / 2, CUBE.len() - 1] {
        assert!(Model::load(&CUBE[..cut], LoadOptions::default()).is_err());
    }
}

#[test]
fn material_settings_come_across_and_toon_or_asked_for_unlit_is_lit() {
    let painted = |toon: bool| {
        edited(CUBE, |d| {
            let mut extensions = json!({"KHR_materials_unlit": {}});
            if toon {
                extensions["VRMC_materials_mtoon"] = json!({"specVersion": "1.0"});
            }
            d["extensionsUsed"] = json!(["KHR_materials_unlit", "VRMC_materials_mtoon"]);
            d["materials"][0] = json!({
                "alphaMode": "MASK",
                "alphaCutoff": 0.25,
                "pbrMetallicRoughness": {"baseColorFactor": [1.0, 0.0, 0.0, 0.5]},
                "extensions": extensions
            });
        })
    };
    let unlit = load(&painted(false));
    let surface = &unlit.surfaces[0];
    assert!(surface.material.unlit && surface.material.tinted);
    assert_eq!(surface.material.pbr().base_alpha, 0.5);
    assert_eq!(
        surface.material.pbr().alpha,
        AlphaMode::Mask { cutoff: 0.25 }
    );
    let relight = LoadOptions {
        relight_unlit: true,
    };
    let asked = Model::load(&painted(false), relight).unwrap();
    assert!(!asked.surfaces[0].material.unlit);
    assert!(!load(&painted(true)).surfaces[0].material.unlit);
}

#[test]
fn a_rigged_material_gets_its_finish_from_its_name_and_its_specular_from_the_file() {
    for (name, expected) in [
        ("Face_Skin", Finish::SKIN),
        ("Eye_Left", Finish::EYE),
        ("Long_Hair", Finish::HAIR),
        ("Jacket", Finish::Plain),
    ] {
        let mut document: Value = serde_json::from_slice(SKIN).unwrap();
        document["materials"] = serde_json::json!([{
            "name": name,
            "extensions": { "KHR_materials_specular": { "specularFactor": 0.5 } },
        }]);
        document["meshes"][0]["primitives"][0]["material"] = 0.into();
        let mut model = load(document.to_string().as_bytes());
        assert_eq!(model.materials, [name]);
        assert_eq!(model.surfaces[0].material.finish, expected, "{name}");
        assert_eq!(model.surfaces[0].material.pbr.specular, 0.25);
        assert_eq!(model.set_finish(name, Finish::Plain), 1);
        assert_eq!(model.surfaces[0].material.finish, Finish::Plain);
        assert_eq!(model.set_finish("no such material", Finish::SKIN), 0);
    }
    let mut still: Value = serde_json::from_slice(SKIN).unwrap();
    still["materials"] = serde_json::json!([{ "name": "Skin" }]);
    still["meshes"][0]["primitives"][0]["material"] = 0.into();
    still.as_object_mut().unwrap().remove("skins");
    for node in still["nodes"].as_array_mut().unwrap() {
        node.as_object_mut().unwrap().remove("skin");
    }
    let model = load(still.to_string().as_bytes());
    assert_eq!(model.surfaces[0].material.finish, Finish::Plain);
}

#[test]
fn a_loaded_model_is_drawn_and_its_pose_shows() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .unwrap();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    let mut renderer = Renderer3d::new(&adapter, &device, &queue);
    for bytes in [SKIN, CUBE] {
        let model = load(bytes);
        let still = Viewer::new(Arc::new(model.scene()), Camera::default()).effects(Effects::NONE);
        let mut draw = |viewer: &Viewer<_>| renderer.render_rgba(viewer, 96, 96).unwrap();
        let pose = at(&model, model.clips[0].duration() * 0.4);
        let rest = draw(&still);
        let live = draw(&still.clone().rigs([model.rig.solve(&pose)]));
        let changed = rest.iter().zip(&live).filter(|(a, b)| a != b).count();
        assert!(changed > 200, "{changed}");
    }
}
