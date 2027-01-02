use glasswork_3d::{
    AlphaMode, Camera, Effects, Finish, LoadOptions, Material, Mixer, Model, Playback, Pose,
    Renderer3d, SpringSim, Up, Viewer,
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
fn a_flat_mixamo_skeleton_gets_bones_and_parents() {
    let mut document: Value = serde_json::from_slice(SKIN).unwrap();
    document.as_object_mut().unwrap().remove("animations");
    document["nodes"] = json!([
        {"skin": 0, "mesh": 0},
        {"name": "mixamorig:LeftArm"},
        {"name": "mixamorig:LeftForeArm", "translation": [0.0, 1.0, 0.0]}
    ]);
    document["scenes"][0]["nodes"] = json!([0, 1, 2]);
    let bytes = serde_json::to_vec(&document).unwrap();
    let model = load(&bytes);
    assert_eq!(model.rig.nodes()[2].parent, Some(1));
    assert_eq!(model.bones["leftLowerArm"], 2);
    assert!(model.notes[0].contains("nested"), "{:?}", model.notes);
    let (low, high) = model.bounds();
    assert!(near(low, [-0.5, 0.0, 0.0]) && near(high, [0.5, 0.0, 2.0]));
    let file = std::env::temp_dir().join(format!("glasswork-bones-{}.gltf", std::process::id()));
    std::fs::write(&file, &bytes).unwrap();
    let bones = Model::bones_in(&file);
    std::fs::remove_file(&file).unwrap();
    assert_eq!(bones.unwrap(), model.bones);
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
fn a_model_loaded_for_a_y_up_world_keeps_the_axes_of_its_file() {
    let old = edited(CUBE, |d| {
        d["extensionsUsed"] = json!(["VRM"]);
        d["extensions"]["VRM"] = json!({"humanoid": {"humanBones": []}});
    });
    for bytes in [SKIN, CUBE, &old] {
        let tall = Model::load_for(Up::Y, bytes, LoadOptions::default()).unwrap();
        let plain = load(bytes);
        let seconds = plain.clips[0].duration() * 0.4;
        let wanted = shape(&plain, &at(&plain, seconds));
        let got = shape(&tall, &at(&tall, seconds));
        let turned = |p: &[f32; 3]| Up::Y.turned_from_z_up(*p);
        assert!(wanted.iter().zip(&got).all(|(a, b)| near(turned(a), *b)));
        assert_eq!(tall.scene().up, Up::Y);
        let mut scene = plain.scene();
        scene.surfaces.clear();
        tall.add_to(&mut scene, 0, |m| *m);
        let (a, b) = (&scene.surfaces[0], &plain.surfaces[0]);
        let alike = |a: &[[f32; 3]], b: &[[f32; 3]]| a.iter().zip(b).all(|(a, b)| near(*a, *b));
        assert!(alike(&a.positions, &b.positions) && alike(&a.normals, &b.normals));
    }
    let tall = Model::load_for(Up::Y, SKIN, LoadOptions::default()).unwrap();
    let (low, high) = tall.bounds();
    assert!(near(low, [-0.5, 0.0, 0.0]) && near(high, [0.5, 2.0, 0.0]));
}

#[test]
fn a_rig_that_lies_on_its_side_in_its_scene_is_refused() {
    let [plain, tall] =
        [Up::Z, Up::Y].map(|up| Model::load_for(up, SKIN, LoadOptions::default()).unwrap());
    let shown = |scene: &Model, rig: &Model| {
        Viewer::new(Arc::new(scene.scene()), Camera::default())
            .rigs([rig.rig.solve(&rig.rig.rest())])
            .unsupported()
    };
    assert_eq!(shown(&plain, &plain), None);
    assert_eq!(shown(&tall, &tall), None);
    assert!(shown(&tall, &plain).unwrap().contains("way up"));
    assert!(shown(&plain, &tall).unwrap().contains("way up"));
}

#[test]
fn a_double_sided_gltf_material_stays_double_sided() {
    for wanted in [false, true] {
        let glb = edited(CUBE, |d| {
            for material in d["materials"].as_array_mut().unwrap() {
                material["doubleSided"] = json!(wanted);
            }
        });
        let sides = load(&glb).surfaces;
        assert!(sides.iter().all(|s| s.material.double_sided == wanted));
    }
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

const TILTED_NORMAL: [u8; 69] = [
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0,
    0, 0, 144, 119, 83, 222, 0, 0, 0, 12, 73, 68, 65, 84, 120, 156, 99, 216, 119, 248, 4, 0, 4,
    140, 2, 74, 135, 31, 63, 90, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

fn plate(tangent: Option<[f32; 4]>) -> Vec<u8> {
    let corners = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0f32]];
    let mut rows: Vec<Vec<f32>> = vec![
        corners.iter().flat_map(|[x, y]| [*x, *y, 0.0]).collect(),
        [[0.0, 0.0, 1.0]; 4].concat(),
        corners
            .iter()
            .flat_map(|[x, y]| [x * 0.5 + 0.5, 0.5 - y * 0.5])
            .collect(),
    ];
    let mut names = vec![
        ("POSITION", "VEC3"),
        ("NORMAL", "VEC3"),
        ("TEXCOORD_0", "VEC2"),
    ];
    if let Some(tangent) = tangent {
        rows.push([tangent; 4].concat());
        names.push(("TANGENT", "VEC4"));
    }
    let mut data: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut attributes) = (vec![], vec![], json!({}));
    for (i, (row, (name, kind))) in rows.iter().zip(names).enumerate() {
        views.push(json!({
            "buffer": 0, "byteOffset": data.len(), "byteLength": row.len() * 4,
        }));
        accessors.push(json!({
            "bufferView": i, "componentType": 5126, "count": 4, "type": kind,
            "min": [-1.0, -1.0, 0.0], "max": [1.0, 1.0, 0.0],
        }));
        if i > 0 {
            let accessor = accessors[i].as_object_mut().unwrap();
            accessor.remove("min");
            accessor.remove("max");
        }
        attributes[name] = i.into();
        data.extend(row.iter().flat_map(|v| v.to_le_bytes()));
    }
    let order = [0u16, 1, 2, 0, 2, 3];
    views.push(json!({ "buffer": 0, "byteOffset": data.len(), "byteLength": 12 }));
    accessors.push(json!({
        "bufferView": views.len() - 1, "componentType": 5123, "count": 6, "type": "SCALAR",
    }));
    data.extend(order.iter().flat_map(|v| v.to_le_bytes()));
    let image = json!({ "bufferView": views.len(), "mimeType": "image/png" });
    views.push(json!({
        "buffer": 0, "byteOffset": data.len(), "byteLength": TILTED_NORMAL.len(),
    }));
    data.extend(TILTED_NORMAL);
    data.resize(data.len().next_multiple_of(4), 0);
    let document = json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "byteLength": data.len() }],
        "bufferViews": views,
        "meshes": [{ "primitives": [{
            "attributes": attributes, "indices": accessors.len() - 1, "material": 0,
        }] }],
        "materials": [{ "normalTexture": { "index": 0 } }],
        "textures": [{ "source": 0 }],
        "images": [image],
        "accessors": accessors,
        "nodes": [{ "mesh": 0 }],
        "scenes": [{ "nodes": [0] }],
    });
    let mut text = serde_json::to_vec(&document).unwrap();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = b"glTF".to_vec();
    let total = HEADER + 2 * CHUNK + text.len() + data.len();
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(data);
    out
}

#[test]
fn authored_tangents_steer_the_normal_map_and_match_generated_ones_when_right() {
    let (adapter, device, queue) = gpu();
    let mut renderer = Renderer3d::new(&adapter, &device, &queue);
    let mut pictures = |tangent| {
        let model = load(&plate(tangent));
        assert_eq!(model.surfaces[0].tangents.is_empty(), tangent.is_none());
        assert!(model.notes.is_empty(), "{:?}", model.notes);
        assert!(model.surfaces[0].normal_map.is_some());
        let camera = Camera {
            yaw: 0.0,
            pitch: 0.0,
            ..Camera::default()
        };
        let still = Viewer::new(Arc::new(model.scene()), camera).effects(Effects::NONE);
        let posed = still.clone().rigs([model.rig.solve(&model.rig.rest())]);
        [still, posed].map(|viewer| {
            let image = renderer.render_rgba(&viewer, 32, 32).unwrap();
            let middle = (16 * 32 + 16) * 4;
            [0, 1, 2].map(|k| image[middle + k])
        })
    };
    let same = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    let generated = pictures(None);
    let right = pictures(Some([1.0, 0.0, 0.0, 1.0]));
    let turned = pictures(Some([-1.0, 0.0, 0.0, 1.0]));
    let mirrored = pictures(Some([1.0, 0.0, 0.0, -1.0]));
    for route in 0..2 {
        assert!(
            same(generated[route], right[route]),
            "{generated:?} {right:?}"
        );
        assert!(!same(generated[route], turned[route]), "{turned:?}");
        assert!(!same(generated[route], mirrored[route]), "{mirrored:?}");
    }
}

fn two_level() -> Vec<u8> {
    let quad = |positions: &[[f32; 3]]| {
        let mut data: Vec<u8> = Vec::new();
        let mut views = vec![];
        let mut accessors = vec![];
        let mut attributes = json!({});
        let rows: Vec<Vec<f32>> = vec![
            positions.iter().flat_map(|p| p.iter().copied()).collect(),
            [[0.0, 0.0, 1.0]; 4].concat(),
        ];
        for (i, row) in rows.iter().enumerate() {
            views.push(
                json!({ "buffer": 0, "byteOffset": data.len(), "byteLength": row.len() * 4 }),
            );
            accessors.push(json!({ "bufferView": i, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-1.0, -1.0, 0.0], "max": [1.0, 1.0, 0.0] }));
            attributes[if i == 0 { "POSITION" } else { "NORMAL" }] = i.into();
            data.extend(row.iter().flat_map(|v| v.to_le_bytes()));
        }
        let order = [0u16, 1, 2, 0, 2, 3];
        views.push(json!({ "buffer": 0, "byteOffset": data.len(), "byteLength": 12 }));
        accessors.push(json!({ "bufferView": views.len() - 1, "componentType": 5123, "count": 6, "type": "SCALAR" }));
        data.extend(order.iter().flat_map(|v| v.to_le_bytes()));
        (data, views, accessors, attributes)
    };
    let (mut data, mut views, mut accessors, attributes) = quad(&[
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ]);
    let base = data.len();
    let (low, low_views, low_accessors, _) = quad(&[
        [-0.5, -0.5, 0.0],
        [0.5, -0.5, 0.0],
        [0.5, 0.5, 0.0],
        [-0.5, 0.5, 0.0],
    ]);
    data.extend(&low);
    let shift = |views: Vec<Value>, off: usize| {
        views
            .into_iter()
            .map(|mut v| {
                v["byteOffset"] = (v["byteOffset"].as_u64().unwrap() + off as u64).into();
                v
            })
            .collect::<Vec<_>>()
    };
    views.extend(shift(low_views, base));
    accessors.extend(low_accessors);
    let high = accessors.len() - 1;
    let document = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["MSFT_lod"],
        "buffers": [{ "byteLength": data.len() }],
        "bufferViews": views,
        "accessors": accessors,
        "meshes": [
            { "primitives": [{ "attributes": attributes, "indices": 2, "material": 0 }] },
            { "primitives": [{ "attributes": { "POSITION": 3, "NORMAL": 4 }, "indices": high, "material": 0 }] },
        ],
        "materials": [{ "name": "level" }],
        "nodes": [
            { "name": "high", "mesh": 0, "translation": [3.0, 0.0, 0.0], "extensions": { "MSFT_lod": { "ids": [1] } }, "extras": { "MSFT_screencoverage": [0.5, 0.01] } },
            { "name": "low", "mesh": 1 },
        ],
        "scenes": [{ "nodes": [0] }],
    });
    let mut text = serde_json::to_vec(&document).unwrap();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = b"glTF".to_vec();
    let total = HEADER + 2 * CHUNK + text.len() + data.len();
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(data);
    out
}

#[test]
fn msft_lod_levels_load_as_one_chain_with_a_screen_coverage_cut() {
    let model = load(&two_level());
    assert_eq!(model.surfaces.len(), 2);
    assert_eq!(model.levels.len(), 1);
    let chain = &model.levels[0];
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0].surfaces, vec![0]);
    assert_eq!(chain[0].cut, 0.5);
    assert_eq!(chain[1].surfaces, vec![1]);
    assert_eq!(chain[1].cut, 0.01);
    let scene = model.scene();
    assert_eq!(scene.levels.len(), 1);
    assert_eq!(scene.levels[0].len(), 2);
    let (low, high) = model.bounds();
    assert!(low[0] > 1.0 && high[0] > 3.0, "low bounds {low:?} {high:?}");
}

#[test]
fn msft_lod_on_an_animated_node_is_not_used_and_is_noted() {
    let bytes = edited(&two_level(), |document| {
        let (view, accessor) = (
            document["bufferViews"].as_array().unwrap().len(),
            document["accessors"].as_array().unwrap().len(),
        );
        document["bufferViews"].as_array_mut().unwrap().extend([
            json!({ "buffer": 0, "byteOffset": 0, "byteLength": 8 }),
            json!({ "buffer": 0, "byteOffset": 8, "byteLength": 24 }),
        ]);
        document["accessors"].as_array_mut().unwrap().extend([
            json!({ "bufferView": view, "componentType": 5126, "count": 2, "type": "SCALAR" }),
            json!({ "bufferView": view + 1, "componentType": 5126, "count": 2, "type": "VEC3" }),
        ]);
        document["animations"] = json!([{
            "channels": [{
                "sampler": 0,
                "target": { "node": 0, "path": "translation" },
            }],
            "samplers": [{
                "input": accessor,
                "interpolation": "LINEAR",
                "output": accessor + 1,
            }],
        }]);
    });
    let model = load(&bytes);
    assert_eq!(model.surfaces.len(), 1);
    assert!(model.levels.is_empty(), "{:?}", model.levels);
    assert!(
        model.notes.iter().any(|n| n.contains("MSFT_lod")),
        "{:?}",
        model.notes
    );
}

fn two_primitive_level() -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    let mut views = vec![];
    let mut accessors = vec![];
    let mut mesh_prims: Vec<Vec<Value>> = vec![vec![], vec![]];
    let mut make = |positions: &[[f32; 3]], level: usize, material: usize| {
        let rows: Vec<Vec<f32>> = vec![
            positions.iter().flat_map(|p| p.iter().copied()).collect(),
            [[0.0, 0.0, 1.0]; 4].concat(),
        ];
        let mut attrs = json!({});
        for (i, row) in rows.iter().enumerate() {
            views.push(
                json!({ "buffer": 0, "byteOffset": data.len(), "byteLength": row.len() * 4 }),
            );
            accessors.push(json!({ "bufferView": views.len() - 1, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-1.0, -1.0, 0.0], "max": [1.0, 1.0, 0.0] }));
            attrs[if i == 0 { "POSITION" } else { "NORMAL" }] = (accessors.len() - 1).into();
            data.extend(row.iter().flat_map(|v| v.to_le_bytes()));
        }
        let order = [0u16, 1, 2, 0, 2, 3];
        views.push(json!({ "buffer": 0, "byteOffset": data.len(), "byteLength": 12 }));
        accessors.push(json!({ "bufferView": views.len() - 1, "componentType": 5123, "count": 6, "type": "SCALAR" }));
        data.extend(order.iter().flat_map(|v| v.to_le_bytes()));
        mesh_prims[level].push(
            json!({ "attributes": attrs, "indices": accessors.len() - 1, "material": material }),
        );
    };
    make(
        &[
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ],
        0,
        0,
    );
    make(
        &[
            [-1.0, -1.0, 1.0],
            [1.0, -1.0, 1.0],
            [1.0, 1.0, 1.0],
            [-1.0, 1.0, 1.0],
        ],
        0,
        1,
    );
    make(
        &[
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
            [0.5, 0.5, 0.0],
            [-0.5, 0.5, 0.0],
        ],
        1,
        0,
    );
    make(
        &[
            [-0.5, -0.5, 1.0],
            [0.5, -0.5, 1.0],
            [0.5, 0.5, 1.0],
            [-0.5, 0.5, 1.0],
        ],
        1,
        1,
    );
    let document = json!({
        "asset": { "version": "2.0" },
        "extensionsUsed": ["MSFT_lod"],
        "buffers": [{ "byteLength": data.len() }],
        "bufferViews": views,
        "accessors": accessors,
        "meshes": [
            { "primitives": mesh_prims[0] },
            { "primitives": mesh_prims[1] },
        ],
        "materials": [{ "name": "a" }, { "name": "b" }],
        "nodes": [
            { "name": "high", "mesh": 0, "extensions": { "MSFT_lod": { "ids": [1] } }, "extras": { "MSFT_screencoverage": [0.5, 0.01] } },
            { "name": "low", "mesh": 1 },
        ],
        "scenes": [{ "nodes": [0] }],
    });
    let mut text = serde_json::to_vec(&document).unwrap();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut out = b"glTF".to_vec();
    let total = HEADER + 2 * CHUNK + text.len() + data.len();
    out.extend(2u32.to_le_bytes());
    out.extend((total as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(data);
    out
}

#[test]
fn msft_lod_level_is_a_set_of_surfaces_one_per_primitive() {
    let model = load(&two_primitive_level());
    assert_eq!(model.surfaces.len(), 4, "{:?}", model.materials);
    assert_eq!(model.levels.len(), 1);
    let chain = &model.levels[0];
    assert_eq!(chain.len(), 2);
    assert_eq!(chain[0].surfaces, vec![0, 1]);
    assert_eq!(chain[0].cut, 0.5);
    assert_eq!(chain[1].surfaces, vec![2, 3]);
    assert_eq!(chain[1].cut, 0.01);
    let scene = model.scene();
    assert_eq!(scene.levels.len(), 1);
    assert_eq!(scene.levels[0].len(), 2);
    assert_eq!(scene.levels[0][0].surfaces, vec![0, 1]);
    assert_eq!(scene.levels[0][1].surfaces, vec![2, 3]);
}

fn gpu() -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .unwrap();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
    (adapter, device, queue)
}

#[test]
fn a_loaded_model_is_drawn_and_its_pose_shows() {
    let (adapter, device, queue) = gpu();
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
