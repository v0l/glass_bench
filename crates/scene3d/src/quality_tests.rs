use super::*;
use crate::gpu_tests::renderer;
use crate::post::glow_sizes;

pub(crate) const SIZE: u32 = 96;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct Finish([u32; 4]);

pub(crate) fn finish(roughness: f32, metallic: f32, clearcoat: f32, emission: f32) -> Finish {
    Finish([roughness, metallic, clearcoat, emission].map(f32::to_bits))
}

impl Material for Finish {
    fn pbr(&self) -> Pbr {
        let [roughness, metallic, clearcoat, emission] = self.0.map(f32::from_bits);
        Pbr {
            roughness,
            metallic,
            clearcoat,
            emission: [emission; 3],
            ..Default::default()
        }
    }
}

pub(crate) fn sphere(centre: V3, radius: f32, colour: V3, material: Finish) -> Surface<Finish> {
    let (rows, columns) = (48, 96);
    let at = |r: usize, c: usize| {
        let (theta, phi) = (
            r as f32 / rows as f32 * std::f32::consts::PI,
            c as f32 / columns as f32 * std::f32::consts::TAU,
        );
        [
            theta.sin() * phi.cos(),
            theta.sin() * phi.sin(),
            theta.cos(),
        ]
    };
    let normals: Vec<V3> = (0..rows)
        .flat_map(|r| (0..columns).map(move |c| (r, c)))
        .flat_map(|(r, c)| {
            [
                (r, c),
                (r + 1, c),
                (r + 1, c + 1),
                (r, c),
                (r + 1, c + 1),
                (r, c + 1),
            ]
        })
        .map(|(r, c)| at(r, c))
        .collect();
    Surface {
        positions: normals
            .iter()
            .map(|n| add(centre, scale(*n, radius)))
            .collect(),
        normals,
        colour,
        material,
        ..Default::default()
    }
}

pub(crate) fn floor(half: f32, z: f32, material: Finish) -> Surface<Finish> {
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

fn above() -> Camera {
    Camera {
        pitch: 1.5699,
        yaw: 0.0,
        ..Camera::default()
    }
}

pub(crate) fn scene(surfaces: Vec<Surface<Finish>>, radius: f32) -> Arc<Scene<Finish>> {
    Arc::new(Scene {
        surfaces,
        radius,
        ..Default::default()
    })
}

fn lamp(azimuth: f32, elevation: f32, intensity: f32) -> Lighting {
    let mut lighting = Lighting {
        follow: false,
        ..Lighting::STUDIO
    };
    lighting.key = Light {
        azimuth,
        elevation,
        intensity,
        ..Light::KEY
    };
    lighting.fill.intensity = 0.0;
    lighting
}

fn shot(viewer: &Viewer<Finish>) -> Vec<[u8; 4]> {
    renderer()
        .render_rgba(viewer, SIZE, SIZE)
        .unwrap()
        .as_chunks::<4>()
        .0
        .to_vec()
}

pub(crate) fn at(image: &[[u8; 4]], x: u32, y: u32) -> [f32; 3] {
    let mut sum = [0.0; 3];
    for dy in 0..3 {
        for dx in 0..3 {
            let p = image[((y + dy - 1) * SIZE + x + dx - 1) as usize];
            for k in 0..3 {
                sum[k] += p[k] as f32 / 9.0;
            }
        }
    }
    sum
}

pub(crate) fn brightness(c: [f32; 3]) -> f32 {
    c.iter().sum::<f32>() / 3.0
}

pub(crate) fn difference(a: &[[u8; 4]], b: &[[u8; 4]]) -> f32 {
    let total: u32 = a
        .iter()
        .zip(b)
        .flat_map(|(a, b)| (0..3).map(|k| a[k].abs_diff(b[k]) as u32))
        .sum();
    total as f32 / (a.len() * 3) as f32
}

#[test]
fn a_background_of_any_colour_comes_out_exactly_as_asked() {
    for colour in [
        [0, 0, 0],
        [20, 22, 26],
        [255, 255, 255],
        [240, 20, 30],
        [128, 200, 90],
    ] {
        let [r, g, b] = colour;
        let style = Style {
            background: rgb8(r, g, b),
            ..Style::default()
        };
        let image = shot(&Viewer::new(scene(vec![], 1.0), above()).style(style));
        for p in &image {
            assert!(
                (0..3).all(|k| p[k].abs_diff(colour[k]) <= 1),
                "{colour:?} became {p:?}"
            );
        }
    }
}

#[test]
fn light_past_white_rolls_off_instead_of_clipping() {
    let bright = |intensity| {
        let style = Style {
            lighting: lamp(0.0, 1.57, intensity),
            ..Style::default()
        };
        let mut plate = floor(4.0, 0.0, finish(1.0, 0.0, 0.0, 0.0));
        plate.colour = [0.9, 0.5, 0.3];
        at(
            &shot(
                &Viewer::new(scene(vec![plate], 1.5), above())
                    .style(style)
                    .effects(Effects::NONE),
            ),
            48,
            48,
        )
    };
    let (one, two, four) = (bright(1.0), bright(2.0), bright(4.0));
    assert!(
        brightness(one) < brightness(two) && brightness(two) < brightness(four),
        "{one:?} {two:?} {four:?}"
    );
    assert!(
        four[0] > four[1] && four[1] > four[2],
        "the hue survives: {four:?}"
    );
}

#[test]
fn realtime_shading_matches_the_path_tracer() {
    let environment = EnvironmentLight {
        backdrop: false,
        ..EnvironmentLight::new(Arc::new(Environment::studio()))
    };
    let mut r = renderer();
    if !r.traces() {
        return;
    }
    for (name, material) in [
        ("matte", finish(1.0, 0.0, 0.0, 0.0)),
        ("plastic", finish(0.4, 0.0, 0.0, 0.0)),
        ("rough metal", finish(0.5, 1.0, 0.0, 0.0)),
        ("polished metal", finish(0.15, 1.0, 0.0, 0.0)),
        ("lacquer", finish(0.7, 0.0, 1.0, 0.0)),
    ] {
        for sky in [None, Some(environment.clone())] {
            let style = Style {
                lighting: lamp(0.6, 0.8, 0.8),
                ..Style::default()
            };
            let ball = scene(vec![sphere([0.0; 3], 1.0, [0.8, 0.45, 0.2], material)], 1.0);
            let viewer = Viewer::new(
                ball,
                Camera {
                    pitch: 0.4,
                    ..Camera::default()
                },
            )
            .style(style)
            .environment(sky.clone())
            .effects(Effects {
                bloom: 0.0,
                ..Effects::default()
            });
            let mut take = |v: &Viewer<Finish>| {
                r.render_rgba(v, SIZE, SIZE)
                    .unwrap()
                    .as_chunks::<4>()
                    .0
                    .to_vec()
            };
            let fast = take(&viewer);
            let truth = take(&viewer.clone().trace(Some(Trace {
                samples: 128,
                bounces: 3,
                per_frame: 16,
            })));
            let error = difference(&fast, &truth);
            println!(
                "{name}, sky {}: mean error {error:.2} of 255",
                sky.is_some()
            );
            assert!(
                error < 5.0,
                "{name}, sky {}: mean error {error:.2}",
                sky.is_some()
            );
        }
    }
}

#[test]
fn reflections_that_skip_tiles_match_a_march_over_every_step() {
    let shiny = finish(0.1, 1.0, 0.0, 0.0);
    let mut parts = vec![floor(3.0, 0.0, shiny)];
    for i in 0..9 {
        let at = [(i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0, 0.5];
        let colour = [0.9, 0.2 + 0.08 * i as f32, 0.3];
        parts.push(sphere(at, 0.15 + 0.03 * i as f32, colour, shiny));
    }
    let world = scene(parts, 2.5);
    let effects = Effects {
        reflections: true,
        ..Effects::NONE
    };
    for (pitch, ortho) in [(0.05, false), (0.4, false), (0.4, true), (1.2, false)] {
        let camera = Camera {
            pitch,
            ortho,
            ..Camera::default()
        };
        let viewer = Viewer::new(world.clone(), camera);
        let drawn = |skips: Option<bool>| {
            let mut renderer = crate::gpu_tests::renderer();
            if let Some(skips) = skips {
                let device = crate::gpu_tests::gpu().0;
                renderer.stages_mut().hdr[0] = Box::new(Reflections::marching(device, skips));
            }
            let effects = match skips {
                Some(_) => effects,
                None => Effects::NONE,
            };
            let viewer = viewer.clone().effects(effects);
            renderer.render_rgba(&viewer, 213, 160).expect("drawn")
        };
        let (plain, every, skipping) = (drawn(None), drawn(Some(false)), drawn(Some(true)));
        let apart =
            |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 1).count();
        assert!(
            apart(&plain, &every) > 200,
            "pitch {pitch} reflects nothing"
        );
        let off = apart(&every, &skipping);
        assert!(
            off <= every.len() / 10_000,
            "pitch {pitch} ortho {ortho}: {off} bytes differ"
        );
    }
}

#[test]
fn polished_metal_reflects_the_environment_and_rough_metal_blurs_it() {
    let environment = EnvironmentLight {
        backdrop: false,
        ..EnvironmentLight::new(Arc::new(Environment::studio()))
    };
    let spread = |roughness| {
        let ball = scene(
            vec![sphere(
                [0.0; 3],
                1.0,
                [0.9; 3],
                finish(roughness, 1.0, 0.0, 0.0),
            )],
            1.0,
        );
        let style = Style {
            lighting: lamp(0.0, 1.0, 0.0),
            ..Style::default()
        };
        let viewer = Viewer::new(ball, Camera::default())
            .style(style)
            .environment(Some(environment.clone()))
            .effects(Effects::NONE);
        let image = shot(&viewer);
        let middle: Vec<f32> = (30..66)
            .flat_map(|y| (30..66).map(move |x| (x, y)))
            .map(|(x, y)| brightness(at(&image, x, y)))
            .collect();
        middle.iter().copied().fold(0.0, f32::max) - middle.iter().copied().fold(255.0, f32::min)
    };
    let (polished, rough) = (spread(0.05), spread(0.9));
    assert!(
        polished > rough * 1.5 && polished > 60.0,
        "polished {polished}, rough {rough}"
    );
}

#[test]
fn a_ball_over_a_floor_casts_a_shadow_away_from_the_light_and_only_there() {
    let world = scene(
        vec![
            floor(3.0, 0.0, finish(1.0, 0.0, 0.0, 0.0)),
            sphere([0.0, 0.0, 1.2], 0.4, [0.8; 3], finish(1.0, 0.0, 0.0, 0.0)),
        ],
        2.2,
    );
    let style = Style {
        lighting: lamp(std::f32::consts::PI, 0.8, 1.0),
        ..Style::default()
    };
    let viewer = Viewer::new(world, above()).style(style);
    let with = shot(&viewer.clone().effects(Effects {
        shadows: true,
        ..Effects::NONE
    }));
    let without = shot(&viewer.effects(Effects::NONE));
    let darker: Vec<(u32, u32)> = (1..SIZE - 1)
        .flat_map(|y| (1..SIZE - 1).map(move |x| (x, y)))
        .filter(|(x, y)| brightness(at(&without, *x, *y)) - brightness(at(&with, *x, *y)) > 20.0)
        .collect();
    assert!(
        darker.len() > 60,
        "only {} pixels are in shadow",
        darker.len()
    );
    let mean_x = darker.iter().map(|(x, _)| *x as f32).sum::<f32>() / darker.len() as f32;
    assert!(
        mean_x > SIZE as f32 / 2.0 + 6.0,
        "the shadow falls away from the light: {mean_x}"
    );
    let lit = (
        brightness(at(&without, 8, 48)),
        brightness(at(&with, 8, 48)),
    );
    assert!(
        (lit.0 - lit.1).abs() < 2.0,
        "the open floor has no shadow acne: {lit:?}"
    );
}

#[test]
fn a_lit_floor_and_ball_have_no_shadow_acne_at_any_light_angle() {
    for elevation in [0.15, 0.5, 1.0, 1.5] {
        let style = Style {
            lighting: lamp(0.7, elevation, 1.0),
            ..Style::default()
        };
        let plate = scene(vec![floor(3.0, 0.0, finish(1.0, 0.0, 0.0, 0.0))], 2.2);
        let viewer = Viewer::new(plate, above()).style(style);
        let with = shot(&viewer.clone().effects(Effects {
            shadows: true,
            ..Effects::NONE
        }));
        let error = difference(&with, &shot(&viewer.effects(Effects::NONE)));
        assert!(
            error < 0.5,
            "elevation {elevation}: mean difference {error}"
        );
    }
}

#[test]
fn a_contact_corner_is_occluded_and_an_open_floor_is_not() {
    let world = scene(
        vec![
            floor(3.0, 0.0, finish(1.0, 0.0, 0.0, 0.0)),
            sphere([0.0, 0.0, 0.5], 0.5, [0.8; 3], finish(1.0, 0.0, 0.0, 0.0)),
        ],
        2.2,
    );
    let style = Style {
        lighting: lamp(0.0, 1.0, 0.0),
        ..Style::default()
    };
    let camera = Camera {
        pitch: 0.7,
        yaw: 0.0,
        zoom: 2.0,
        ..Camera::default()
    };
    for ortho in [false, true] {
        let viewer = Viewer::new(world.clone(), Camera { ortho, ..camera }).style(style);
        let with = shot(&viewer.clone().effects(Effects {
            occlusion: true,
            occlusion_radius: 0.2,
            ..Effects::NONE
        }));
        let without = shot(&viewer.effects(Effects::NONE));
        let drop = |x, y| brightness(at(&without, x, y)) - brightness(at(&with, x, y));
        let deepest = (1..SIZE - 1)
            .flat_map(|y| (1..SIZE - 1).map(move |x| (x, y)))
            .map(|(x, y)| drop(x, y))
            .fold(0.0, f32::max);
        println!("ortho {ortho}: contact darkens by {deepest}");
        assert!(
            deepest > 20.0,
            "ortho {ortho}: the contact only darkens by {deepest}"
        );
        assert!(
            drop(12, 48).abs() < 6.0,
            "ortho {ortho}: the open floor darkens by {}",
            drop(12, 48)
        );
    }
}

#[test]
fn a_glowing_ball_blooms_past_its_edge_and_a_dull_one_does_not() {
    let ring = |emission, bloom| {
        let ball = scene(
            vec![sphere(
                [0.0; 3],
                0.4,
                [0.1; 3],
                finish(1.0, 0.0, 0.0, emission),
            )],
            1.0,
        );
        let image = shot(&Viewer::new(ball, above()).effects(Effects {
            bloom,
            ..Effects::NONE
        }));
        brightness(at(&image, 78, 48))
    };
    assert!(
        ring(12.0, 1.0) > ring(12.0, 0.0) + 8.0,
        "{} against {}",
        ring(12.0, 1.0),
        ring(12.0, 0.0)
    );
    assert!((ring(0.2, 1.0) - ring(0.2, 0.0)).abs() < 1.0);
}

#[test]
fn a_bright_line_does_not_glow_when_bloom_is_on() {
    let line = Lines {
        segments: vec![[[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]]],
        colour: [0.75, 0.88, 1.0],
        width: 3.0,
        ..Default::default()
    };
    let world = Arc::new(Scene::<Finish> {
        lines: vec![line],
        radius: 1.0,
        ..Default::default()
    });
    let take = |bloom| {
        let effects = Effects {
            bloom,
            ..Effects::NONE
        };
        shot(&Viewer::new(world.clone(), above()).effects(effects))
    };
    let (with, without) = (take(1.0), take(0.0));
    let beside = |image: &[[u8; 4]]| brightness(at(image, 48, 40));
    assert!((beside(&with) - beside(&without)).abs() < 2.0);
    assert!(brightness(at(&with, 48, 48)) > beside(&with) + 60.0);
}

#[test]
fn debug_modes_are_not_tone_mapped_or_lit() {
    let plate = scene(vec![floor(4.0, 0.0, finish(1.0, 0.0, 0.0, 9.0))], 1.5);
    let viewer = Viewer::new(plate, above());
    let normals = at(&shot(&viewer.clone().mode(RenderMode::Normals)), 48, 48);
    for (got, want) in normals.into_iter().zip([127.5, 127.5, 255.0]) {
        assert!((got - want).abs() <= 1.0, "{normals:?}");
    }
    for mode in RenderMode::ALL {
        if mode != RenderMode::Traversal {
            shot(&viewer.clone().mode(mode));
        }
    }
}

#[test]
fn the_glow_chain_fits_every_target_size() {
    for size in [
        [1, 1],
        [2, 900],
        [96, 96],
        [390, 844],
        [1920, 1080],
        [7680, 4320],
    ] {
        let sizes = glow_sizes(size);
        assert!(
            !sizes.is_empty() && sizes.iter().flatten().all(|v| *v > 0),
            "{size:?}: {sizes:?}"
        );
        assert!(
            sizes
                .windows(2)
                .all(|w| w[1][0] <= w[0][0] && w[1][1] <= w[0][1])
        );
    }
    let tiny = Viewer::new(
        scene(vec![floor(1.0, 0.0, finish(0.5, 0.0, 0.0, 9.0))], 1.0),
        above(),
    );
    for (w, h) in [(1, 1), (3, 200), (17, 5)] {
        assert_eq!(
            renderer().render_rgba(&tiny, w, h).unwrap().len(),
            (w * h * 4) as usize
        );
    }
}

#[test]
fn a_uniform_sky_lights_every_direction_by_pi_times_its_radiance() {
    let sky = Environment::new(64, 32, vec![[1.0, 0.5, 0.25]; 64 * 32]);
    let [flat, rest @ ..] = sky.irradiance();
    for (got, want) in flat.iter().zip([1.0, 0.5, 0.25]) {
        assert!((got - want * std::f32::consts::PI).abs() < 0.02, "{flat:?}");
    }
    assert!(rest.iter().flatten().all(|v| v.abs() < 0.02), "{rest:?}");
}
