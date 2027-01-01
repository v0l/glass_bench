use super::*;
use crate::gpu_tests::renderer;
use crate::quality_tests::{Finish, SIZE, difference, finish, floor, scene, sphere};

const MOST_TWIN_ERROR: f32 = 0.6;

fn turned(from: &Scene<Finish>, up: Up) -> Arc<Scene<Finish>> {
    let turn = |v: &V3| Up::Y.turned_from_z_up(*v);
    Arc::new(Scene {
        surfaces: from
            .surfaces
            .iter()
            .map(|s| Surface {
                positions: s.positions.iter().map(turn).collect(),
                normals: s.normals.iter().map(turn).collect(),
                ..s.clone()
            })
            .collect(),
        centre: turn(&from.centre),
        radius: from.radius,
        up,
        ..Default::default()
    })
}

fn world() -> Arc<Scene<Finish>> {
    let glossy = finish(0.15, 1.0, 0.0, 0.0);
    let matte = finish(0.8, 0.0, 0.0, 0.0);
    let mut flat = floor(1.2, -0.4, matte);
    flat.normals.clear();
    scene(
        vec![
            flat,
            sphere([0.35, -0.2, 0.1], 0.45, [0.9, 0.5, 0.2], glossy),
            sphere([-0.5, 0.3, 0.0], 0.35, [0.3, 0.6, 0.9], matte),
        ],
        1.3,
    )
}

fn sky() -> EnvironmentLight {
    let (wide, high) = (32, 16);
    let rgb = (0..wide * high)
        .map(|i| {
            let (x, y) = (i % wide, i / wide);
            let height = 1.0 - (y as f32 + 0.5) / high as f32;
            [height, if x < wide / 4 { 1.2 } else { 0.1 }, 1.0 - height]
        })
        .collect();
    EnvironmentLight {
        turn: 0.5,
        ..EnvironmentLight::new(Arc::new(Environment::new(wide, high, rgb)))
    }
}

fn standing() -> Lighting {
    Lighting {
        key: Light {
            azimuth: -1.9,
            elevation: 0.7,
            ..Light::KEY
        },
        follow: false,
        ..Lighting::STUDIO
    }
}

#[test]
fn a_y_up_world_draws_the_picture_of_its_z_up_twin() {
    let mut r = renderer();
    let plain = world();
    let (right, wrong) = (turned(&plain, Up::Y), turned(&plain, Up::Z));
    let panel = AreaLight {
        position: [0.9, -1.4, 1.6],
        target: [0.0; 3],
        size: [1.4, 0.3],
        power: 30.0,
        colour: Color::WHITE,
    };
    let vantage = Vantage {
        eye: [1.2, -2.6, 1.1],
        target: [0.0; 3],
        up: [0.0; 3],
        fov_y: 0.8,
        near: 0.1,
        far: 20.0,
    };
    let trace = Trace {
        samples: 1024,
        bounces: 2,
        per_frame: 32,
    };
    let turn = |v: V3| Up::Y.turned_from_z_up(v);
    for (name, placed, lit, panelled, traced) in [
        ("orbit", false, false, false, false),
        ("vantage under a sky", true, true, false, false),
        ("panel", false, false, true, false),
        ("traced", false, false, true, true),
        ("traced under a sky", true, true, false, true),
    ] {
        let mut shot = |scene: &Arc<Scene<Finish>>, turned: bool| {
            let to = |v: V3| if turned { turn(v) } else { v };
            let viewer = Viewer::new(scene.clone(), Camera::default())
                .lighting(standing())
                .effects(Effects::HIGH)
                .environment(lit.then(sky))
                .vantage(placed.then_some(Vantage {
                    eye: to(vantage.eye),
                    target: to(vantage.target),
                    ..vantage
                }))
                .area_lights(if panelled {
                    vec![AreaLight {
                        position: to(panel.position),
                        target: to(panel.target),
                        ..panel
                    }]
                } else {
                    Vec::new()
                })
                .trace(traced.then_some(trace));
            let image = r.render_rgba(&viewer, SIZE, SIZE).unwrap();
            image.as_chunks::<4>().0.to_vec()
        };
        let wanted = shot(&plain, false);
        let same = difference(&wanted, &shot(&right, true));
        let sideways = difference(&wanted, &shot(&wrong, true));
        println!("{name}: {same} against {sideways}");
        assert!(same < MOST_TWIN_ERROR, "{name}: {same}");
        assert!(sideways > 5.0 * same.max(0.5), "{name}: {sideways}");
    }
}

#[test]
fn a_turn_to_z_up_and_back_changes_nothing() {
    for up in [Up::Z, Up::Y] {
        let v = [1.0, 2.0, 3.0];
        assert_eq!(up.turned_from_z_up(up.to_z_up(v)), v);
        assert_eq!(up.to_z_up(up.axis()), [0.0, 0.0, 1.0]);
    }
    assert_eq!(Up::Y.axis(), [0.0, 1.0, 0.0]);
}

#[test]
fn orbit_zoom_and_picking_follow_the_way_up() {
    let plain = world();
    let tall = turned(&plain, Up::Y);
    let size = point(200.0, 120.0);
    let camera = Camera::default();
    let near = |a: V3, b: V3| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-4);
    let turn = |v: V3| Up::Y.turned_from_z_up(v);
    let (a, b) = (view(&plain, &camera, size), view(&tall, &camera, size));
    assert!(near(turn(a.eye), b.eye) && near(turn(a.up), b.up));
    let pivot = [0.2, 0.1, 0.0];
    let a = camera.orbited(&plain, size, 0.4, 0.2, pivot);
    let b = camera.orbited(&tall, size, 0.4, 0.2, turn(pivot));
    assert!(near(turn(a.shift), b.shift));
    let rect = Rect::new(0.0, 0.0, size.x, size.y);
    let middle = point(100.0, 60.0);
    let hit = |scene: &Arc<Scene<Finish>>| {
        let viewer = Viewer::new(scene.clone(), camera);
        viewer.pick(rect, middle).unwrap()
    };
    assert_eq!(hit(&plain).surface, hit(&tall).surface);
    assert!(near(turn(hit(&plain).point), hit(&tall).point));
}
