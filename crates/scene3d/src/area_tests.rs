use super::*;
use crate::gpu_tests::renderer;
use crate::quality_tests::{
    Finish, SIZE, at, brightness, difference, finish, floor, scene, sphere,
};

const DARK: Lighting = Lighting {
    key: Light {
        intensity: 0.0,
        ..Light::KEY
    },
    fill: Light {
        intensity: 0.0,
        ..Light::FILL
    },
    ambient: 0.0,
    ..Lighting::STUDIO
};

fn softbox(position: V3, size: [f32; 2], power: f32) -> AreaLight {
    AreaLight {
        position,
        target: [0.0; 3],
        size,
        power,
        colour: Color::WHITE,
    }
}

fn viewer(surfaces: Vec<Surface<Finish>>, pitch: f32, lights: Vec<AreaLight>) -> Viewer<Finish> {
    let camera = Camera {
        pitch,
        yaw: 0.0,
        ..Camera::default()
    };
    Viewer::new(scene(surfaces, 1.3), camera)
        .style(Style {
            background: Color::BLACK,
            lighting: DARK,
            ..Style::default()
        })
        .effects(Effects {
            bloom: 0.0,
            occlusion: false,
            reflections: false,
            ..Effects::HIGH
        })
        .area_lights(lights)
}

fn take(r: &mut Renderer3d, viewer: &Viewer<Finish>) -> Vec<[u8; 4]> {
    let image = r.render_rgba(viewer, SIZE, SIZE).unwrap();
    image.as_chunks::<4>().0.to_vec()
}

fn truth(viewer: &Viewer<Finish>) -> Viewer<Finish> {
    viewer.clone().trace(Some(Trace {
        samples: 256,
        bounces: 1,
        per_frame: 32,
    }))
}

fn ball_on_floor(material: Finish) -> Vec<Surface<Finish>> {
    vec![
        sphere([0.0, 0.0, 0.0], 0.5, [0.8, 0.45, 0.2], material),
        floor(2.0, -0.5, finish(1.0, 0.0, 0.0, 0.0)),
    ]
}

#[test]
fn panels_light_a_ball_and_its_shadow_as_the_path_tracer_does() {
    let mut r = renderer();
    if !r.traces() {
        return;
    }
    let mut worst: f32 = 0.0;
    for (name, material) in [
        ("matte", finish(1.0, 0.0, 0.0, 0.0)),
        ("plastic", finish(0.4, 0.0, 0.0, 0.0)),
        ("rough metal", finish(0.5, 1.0, 0.0, 0.0)),
        ("lacquer", finish(0.7, 0.0, 1.0, 0.0)),
    ] {
        for (rig, lights) in [
            ("one", vec![softbox([-1.2, -1.6, 1.2], [1.0, 1.0], 25.0)]),
            (
                "six",
                vec![
                    softbox([-1.2, -1.6, 1.2], [1.0, 1.0], 10.0),
                    softbox([1.4, -1.9, 0.4], [1.6, 1.6], 6.0),
                    softbox([0.0, 0.0, 2.0], [0.3, 1.2], 3.0),
                    softbox([-1.3, 1.1, 0.7], [0.5, 1.2], 4.0),
                    softbox([1.4, 1.0, 0.6], [0.5, 1.2], 4.0),
                    softbox([0.3, -2.5, 1.5], [0.2, 0.2], 4.0),
                ],
            ),
        ] {
            let viewer = viewer(ball_on_floor(material), 0.6, lights);
            let fast = take(&mut r, &viewer);
            let error = difference(&fast, &take(&mut r, &truth(&viewer)));
            println!("{name}, {rig}: mean error {error:.2} of 255");
            worst = worst.max(error);
        }
    }
    assert!(worst < 5.0, "mean error {worst:.2} of 255");
}

#[test]
fn only_a_scene_with_a_shining_panel_pays_for_area_light_shading() {
    let mut r = renderer();
    let panel = softbox([-1.2, -1.6, 1.2], [1.0, 1.0], 25.0);
    let dark = AreaLight {
        power: 0.0,
        ..panel
    };
    let mut draw = |lights| {
        let mut viewer = viewer(ball_on_floor(finish(0.4, 0.0, 0.0, 0.0)), 0.6, lights);
        viewer.style.lighting = Lighting::STUDIO;
        let image = take(&mut r, &viewer);
        (image, r.shades_panels())
    };
    let (unlit, paid) = draw(vec![]);
    assert!(!paid);
    let (lit, paid) = draw(vec![panel]);
    assert!(paid);
    assert!(difference(&lit, &unlit) > 1.0);
    for lights in [vec![dark], vec![]] {
        let (again, paid) = draw(lights);
        assert!(!paid);
        assert!(again == unlit);
    }
}

#[test]
fn a_larger_panel_casts_a_softer_shadow() {
    let mut r = renderer();
    let edge = |r: &mut Renderer3d, size: f32| {
        let lights = vec![softbox([0.0, 0.0, 3.0], [size, size], 60.0)];
        let mut surfaces = ball_on_floor(finish(1.0, 0.0, 0.0, 0.0));
        surfaces[0] = sphere([0.0, 0.0, 0.6], 0.3, [0.8; 3], finish(1.0, 0.0, 0.0, 0.0));
        let shaded = viewer(surfaces, 1.5699, lights);
        let open = shaded.clone().effects(Effects {
            shadows: false,
            ..Effects::HIGH
        });
        let (shaded, open) = (take(r, &shaded), take(r, &open));
        let light = |image: &[[u8; 4]], x| brightness(at(image, x, SIZE / 2));
        (2..SIZE - 2)
            .map(|x| light(&shaded, x) / light(&open, x))
            .filter(|share| (0.1..0.9).contains(share))
            .count()
    };
    let (small, large) = (edge(&mut r, 0.05), edge(&mut r, 1.2));
    assert!(large > small + 3, "small {small} px, large {large} px");
}

#[test]
fn a_panel_lights_only_what_it_faces() {
    let mut r = renderer();
    let ground = vec![floor(1.0, 0.0, finish(1.0, 0.0, 0.0, 0.0))];
    let towards = softbox([0.0, 0.0, 1.5], [0.5, 0.5], 20.0);
    let away = AreaLight {
        target: [0.0, 0.0, 3.0],
        ..towards
    };
    let mut middle = |light| {
        let image = take(&mut r, &viewer(ground.clone(), 1.5699, vec![light]));
        brightness(at(&image, SIZE / 2, SIZE / 2))
    };
    assert!(middle(towards) > 60.0);
    assert_eq!(middle(away), 0.0);
}

#[test]
fn a_lit_floor_has_no_acne_under_a_slanting_panel() {
    let mut r = renderer();
    for height in [0.3, 1.0, 2.5] {
        let light = softbox([-2.0, -1.0, height], [0.8, 0.8], 40.0);
        let ground = vec![floor(1.0, 0.0, finish(1.0, 0.0, 0.0, 0.0))];
        let shaded = viewer(ground, 1.2, vec![light]);
        let open = shaded.clone().effects(Effects {
            shadows: false,
            ..Effects::HIGH
        });
        let shaded = shaded.effects(Effects::HIGH);
        let error = difference(&take(&mut r, &shaded), &take(&mut r, &open));
        assert!(error < 0.3, "height {height}: {error}");
    }
}
