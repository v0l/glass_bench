use super::gpu_tests::renderer;
use super::*;

const SIZE: u32 = 128;
const RINGS: usize = 9;
const SIDES: usize = 12;

fn tube_skin() -> Skin {
    let mut skin = Skin::default();
    let mut bulge = MorphTarget::default();
    for ring in 0..RINGS {
        let up = ring as f32 / (RINGS - 1) as f32;
        for side in 0..SIDES {
            let across = side as f32 / SIDES as f32;
            let turn = across * std::f32::consts::TAU;
            let out = [turn.cos(), turn.sin(), 0.0];
            skin.positions.push([out[0] * 0.3, out[1] * 0.3, up * 2.0]);
            skin.normals.push(out);
            skin.uvs.push([across, up]);
            skin.influences.push(vec![(0, 1.0 - up), (1, up)]);
            let swell = (up * std::f32::consts::PI).sin() * 0.5;
            bulge.positions.push(scale(out, swell));
            bulge.normals.push([0.0, 0.0, up - 0.5]);
        }
    }
    for ring in 0..RINGS - 1 {
        for side in 0..SIDES {
            let at = |r: usize, s: usize| (r * SIDES + s % SIDES) as u32;
            let [a, b, c, d] = [
                at(ring, side),
                at(ring, side + 1),
                at(ring + 1, side + 1),
                at(ring + 1, side),
            ];
            skin.indices.extend([a, b, c, a, c, d]);
        }
    }
    skin.targets = vec![bulge];
    skin
}

fn tube() -> Arc<Rig> {
    let node = |parent, z| Node {
        parent,
        rest: Transform {
            translation: [0.0, 0.0, z],
            ..Default::default()
        },
        ..Default::default()
    };
    let mut lowered = IDENTITY;
    lowered[14] = -1.0;
    let joint = |node, inverse_bind| Joint { node, inverse_bind };
    let source = RigSource {
        nodes: vec![node(None, 0.0), node(Some(0), 1.0)],
        joints: vec![joint(0, IDENTITY), joint(1, lowered)],
        morphs: vec![Morph {
            name: "bulge".into(),
            rest: 0.0,
        }],
        skins: vec![tube_skin()],
        ..Default::default()
    };
    Arc::new(Rig::new(source).unwrap())
}

fn resting(rig: &Arc<Rig>) -> Posed {
    rig.solve(&rig.rest())
}

fn bent(rig: &Arc<Rig>) -> Posed {
    let mut pose = rig.rest();
    pose.turn(rig, 1, [0.0, 1.0, 0.0], 0.9);
    pose.turn(rig, 0, [0.0, 0.0, 1.0], 0.4);
    pose.set_morph(rig, "bulge", 0.8);
    rig.solve(&pose)
}

fn surface(posed: &Posed) -> Surface {
    let (positions, normals) = posed.shape(0).unwrap();
    let skin = tube_skin();
    Surface {
        positions,
        normals,
        uvs: skin.indices.iter().map(|i| skin.uvs[*i as usize]).collect(),
        colour: [0.8, 0.5, 0.3],
        ..Default::default()
    }
}

fn floor() -> Surface {
    let [a, b, c, d] = [
        [-3.0, -3.0, 0.0],
        [3.0, -3.0, 0.0],
        [3.0, 3.0, 0.0],
        [-3.0, 3.0, 0.0],
    ];
    Surface {
        positions: vec![a, b, c, a, c, d],
        normals: vec![[0.0, 0.0, 1.0]; 6],
        colour: [0.7; 3],
        ..Default::default()
    }
}

fn viewer(surfaces: Vec<Surface>) -> Viewer {
    let scene = Scene {
        surfaces,
        centre: [0.0, 0.0, 1.0],
        radius: 1.6,
        ..Default::default()
    };
    Viewer::new(Arc::new(scene), Camera::default())
}

fn image(renderer: &mut Renderer3d, viewer: &Viewer) -> Vec<u8> {
    renderer.render_rgba(viewer, SIZE, SIZE).unwrap()
}

fn apart(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 3).count()
}

pub(crate) fn draw_a_bent_rig(renderer: &mut Renderer3d) {
    let rig = tube();
    let posed = bent(&rig);
    let live = viewer(vec![floor(), surface(&resting(&rig))]).rigs([posed.at_surface(1)]);
    image(renderer, &live);
}

#[test]
fn every_route_draws_the_pose_as_if_its_vertices_were_uploaded() {
    let rig = tube();
    let still = viewer(vec![floor(), surface(&resting(&rig))]);
    let mut renderer = renderer();
    let posed = bent(&rig);
    let wanted = image(&mut renderer, &viewer(vec![floor(), surface(&posed)]));
    let unposed = image(&mut renderer, &still);
    assert!(apart(&unposed, &wanted) > 2000, "the pose must show");
    let live = still.clone().rigs([posed.at_surface(1)]);
    let uploads = renderer.uploads();
    for allowed in [true, false] {
        renderer.allow_compute_deform(allowed);
        let drawn = image(&mut renderer, &live);
        let route = renderer.deform_route(live.scene()).unwrap();
        assert!(allowed || matches!(route, DeformRoute::Cpu(_)));
        let off = apart(&drawn, &wanted);
        assert!(off < 60, "{route:?}: {off} channels differ");
        let back = still.clone().rigs([resting(&rig).at_surface(1)]);
        assert!(apart(&image(&mut renderer, &back), &unposed) < 60);
        assert_eq!(image(&mut renderer, &still), unposed);
    }
    assert_eq!(renderer.uploads(), uploads, "a pose is not a new scene");
}

#[test]
fn a_faded_rig_blends_in_the_order_of_its_pose() {
    let rig = tube();
    let posed = bent(&rig);
    let faded = |surface: Surface| {
        let look = Look {
            opacity: 0.5,
            ..Look::default()
        };
        viewer(vec![surface]).looks(vec![look])
    };
    let mut renderer = renderer();
    let wanted = image(&mut renderer, &faded(surface(&posed)));
    let live = faded(surface(&resting(&rig))).rigs([posed]);
    for allowed in [true, false] {
        renderer.allow_compute_deform(allowed);
        let off = apart(&image(&mut renderer, &live), &wanted);
        assert!(off < 60, "compute {allowed}: {off} channels differ");
        assert!(renderer.last_drawn().triangles_sorted > 0);
    }
}

#[test]
fn compute_deforms_only_the_vertices_the_draws_share() {
    let rig = tube();
    let mut renderer = renderer();
    renderer.allow_compute_deform(true);
    let live = viewer(vec![floor(), surface(&resting(&rig))]).rigs([bent(&rig).at_surface(1)]);
    let shared = image(&mut renderer, &live);
    if renderer.deform_route(live.scene()) != Some(DeformRoute::Compute) {
        return;
    }
    let every = rig.triangles() as u32 * 3;
    let few = renderer.last_drawn().vertices_deformed;
    assert!(few > 0 && few < every / 2, "{few} of {every}");
    let alone = live.clone().culling(Culling::OFF);
    assert_eq!(image(&mut renderer, &alone), shared);
    assert_eq!(renderer.last_drawn().vertices_deformed, every);
    let wires =
        |renderer: &mut Renderer3d| image(renderer, &live.clone().mode(RenderMode::Wireframe));
    let after = wires(&mut renderer);
    assert_eq!(renderer.last_drawn().vertices_deformed, every);
    assert_eq!(after, wires(&mut super::gpu_tests::renderer()));
}

#[test]
fn a_still_after_a_rigged_draw_is_drawn_like_a_first_one() {
    let rig = tube();
    let still = viewer(vec![floor(), surface(&resting(&rig))]);
    let live = still.clone().rigs([bent(&rig).at_surface(1)]);
    let drawn = |renderer: &mut Renderer3d, size| {
        let image = renderer.render_rgba(&still, size, size).unwrap();
        (renderer.last_drawn(), image)
    };
    for size in [8, 16, 32, SIZE] {
        let first = drawn(&mut renderer(), size);
        let mut used = renderer();
        used.render_rgba(&live, size, size).unwrap();
        let after = drawn(&mut used, size);
        assert_eq!(after.0, first.0, "at {size}");
        assert_eq!(after.1, first.1, "at {size}");
    }
}

#[test]
fn one_rig_can_stand_twice_in_a_scene_in_two_poses() {
    let rig = tube();
    let (rest, bent) = (resting(&rig), bent(&rig));
    let both = viewer(vec![surface(&rest), surface(&rest)]);
    let mut renderer = renderer();
    let wanted = image(&mut renderer, &viewer(vec![surface(&rest), surface(&bent)]));
    for allowed in [true, false] {
        renderer.allow_compute_deform(allowed);
        let live = both
            .clone()
            .rigs([rest.clone(), bent.clone().at_surface(1)]);
        assert!(apart(&image(&mut renderer, &live), &wanted) < 60);
    }
}

#[test]
fn a_rig_no_pass_needs_is_not_deformed_and_one_that_moves_into_view_is_drawn() {
    let rig = tube();
    let framed = |posed| {
        let still = viewer(vec![surface(&resting(&rig))]).rigs([posed]);
        still.effects(Effects {
            shadows: false,
            ..Effects::default()
        })
    };
    let mut away = rig.rest();
    away.nodes[0].translation[0] += 100.0;
    let mut renderer = renderer();
    for allowed in [true, false] {
        renderer.allow_compute_deform(allowed);
        image(&mut renderer, &framed(rig.solve(&away)));
        let drawn = renderer.last_drawn();
        assert_eq!((drawn.batches, drawn.rigs_skipped), (0, 1), "{drawn:?}");
        let back = framed(bent(&rig));
        let seen = image(&mut renderer, &back);
        assert_eq!(renderer.last_drawn().rigs_skipped, 0);
        let every = back.culling(Culling::OFF);
        assert_eq!(apart(&seen, &image(&mut renderer, &every)), 0);
    }
}

#[test]
fn a_pick_hits_the_pose_and_not_the_rest_shape() {
    let rig = tube();
    let still = viewer(vec![surface(&resting(&rig))]);
    let mut pose = rig.rest();
    pose.turn(&rig, 0, [0.0, 1.0, 0.0], std::f32::consts::FRAC_PI_2);
    let live = still.clone().rigs([rig.solve(&pose)]);
    let area = Rect::new(0.0, 0.0, 200.0, 200.0);
    let at = |p: V3| still.projector(area).project(p).unwrap();
    let (top, side) = (at([0.0, 0.0, 1.8]), at([1.4, 0.0, 0.0]));
    assert!(still.pick(area, top).is_some() && still.pick(area, side).is_none());
    assert!(live.pick(area, top).is_none() && live.pick(area, side).is_some());
}

#[test]
fn a_rig_is_refused_where_it_cannot_be_drawn() {
    let rig = tube();
    let posed = resting(&rig);
    let still = viewer(vec![floor(), surface(&posed)]);
    let misplaced = still.clone().rigs([posed.clone()]);
    assert!(misplaced.unsupported().is_some());
    assert!(renderer().render_rgba(&misplaced, 8, 8).is_err());
    let placed = still.rigs([posed.at_surface(1)]);
    assert!(placed.unsupported().is_none());
    let traced = placed.trace(Some(Trace::default()));
    assert!(traced.unsupported().is_some());
}
