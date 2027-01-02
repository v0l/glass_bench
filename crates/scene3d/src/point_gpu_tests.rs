use super::*;
use crate::gpu_tests::renderer;
use crate::quality_tests::{SIZE, at, brightness, difference, floor, sphere};

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Look {
    #[default]
    Matte,
    Coated,
    Rough,
    Skin,
    Hair,
}

impl Material for Look {
    fn pbr(&self) -> Pbr {
        Pbr {
            roughness: match self {
                Look::Coated | Look::Rough => 1.0,
                _ => 0.6,
            },
            clearcoat: if *self == Look::Coated { 1.0 } else { 0.0 },
            ..Default::default()
        }
    }

    fn finish(&self) -> Finish {
        match self {
            Look::Skin => Finish::Skin {
                scatter: 0.02,
                detail: 0.0,
                detail_size: 0.01,
            },
            Look::Hair => Finish::Hair { strand: [0.0, 1.0] },
            _ => Finish::Plain,
        }
    }
}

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

fn dressed(from: Surface<crate::quality_tests::Finish>, look: Look) -> Surface<Look> {
    Surface {
        positions: from.positions,
        normals: from.normals,
        uvs: from.uvs,
        tangents: from.tangents,
        colours: from.colours,
        colour: from.colour,
        texture: from.texture,
        normal_map: from.normal_map,
        metal_rough_map: from.metal_rough_map,
        occlusion_map: from.occlusion_map,
        emission_map: from.emission_map,
        material: look,
        group: from.group,
    }
}

fn slab(half: f32, z: f32) -> Surface<Look> {
    dressed(floor(half, z, Default::default()), Look::Matte)
}

fn ball(look: Look) -> Surface<Look> {
    dressed(
        sphere([0.0; 3], 0.5, [0.8, 0.45, 0.2], Default::default()),
        look,
    )
}

fn viewer(surfaces: Vec<Surface<Look>>, lights: Vec<PointLight>) -> Viewer<Look> {
    let camera = Camera {
        pitch: 1.2,
        yaw: 0.0,
        ..Camera::default()
    };
    let built = Arc::new(Scene {
        surfaces,
        radius: 1.3,
        ..Default::default()
    });
    Viewer::new(built, camera)
        .style(Style {
            background: Color::BLACK,
            lighting: DARK,
            ..Style::default()
        })
        .edges(false)
        .effects(Effects {
            bloom: 0.0,
            occlusion: false,
            reflections: false,
            ..Effects::HIGH
        })
        .point_lights(lights)
}

fn take(r: &mut Renderer3d, viewer: &Viewer<Look>) -> Vec<[u8; 4]> {
    let image = r.render_rgba(viewer, SIZE, SIZE).unwrap();
    image.as_chunks::<4>().0.to_vec()
}

fn level(image: &[[u8; 4]]) -> f32 {
    image.iter().map(|p| p[0] as f32).sum::<f32>() / image.len() as f32
}

fn bulb(at: V3, range: f32) -> PointLight {
    PointLight::new(at, Color::WHITE, 3.0).range(range)
}

fn lamp(at: V3, outer: f32) -> PointLight {
    bulb(at, 8.0).spot([at[0], at[1], 0.0], outer * 0.5, outer)
}

#[test]
fn a_scene_with_no_shining_local_light_draws_the_same_pixels() {
    let mut r = renderer();
    let plain = viewer(vec![ball(Look::Matte), slab(1.5, -0.5)], vec![]).lighting(Lighting::STUDIO);
    let dead = plain.clone().point_lights(vec![
        PointLight::new([0.0, 0.0, 2.0], Color::WHITE, 0.0).range(4.0),
    ]);
    let far = plain.clone().point_lights(vec![bulb([9.0, 0.0, 9.0], 1.0)]);
    let before = take(&mut r, &plain);
    assert_eq!(difference(&before, &take(&mut r, &dead)), 0.0);
    assert_eq!(difference(&before, &take(&mut r, &far)), 0.0);
}

#[test]
fn a_point_light_stops_at_its_range() {
    let mut r = renderer();
    let mut lit = |range| {
        level(&take(
            &mut r,
            &viewer(vec![slab(1.5, -0.5)], vec![bulb([0.0, 0.0, 0.5], range)]),
        ))
    };
    let (long, short, out) = (lit(6.0), lit(1.5), lit(0.9));
    assert!(long > short && short > 0.0, "{long} {short}");
    assert_eq!(out, 0.0);
}

#[test]
fn a_spot_cone_widens_what_it_lights_and_ends_at_its_edge() {
    let mut r = renderer();
    let mut shot = |outer| {
        take(
            &mut r,
            &viewer(vec![slab(1.5, -0.5)], vec![lamp([0.0, 0.0, 1.0], outer)]),
        )
    };
    let (narrow, wide) = (shot(0.2), shot(0.7));
    assert!(
        level(&wide) > level(&narrow) * 2.0,
        "{} {}",
        level(&wide),
        level(&narrow)
    );
    assert!(brightness(at(&narrow, SIZE / 2, SIZE / 2)) > 5.0);
    assert_eq!(brightness(at(&narrow, SIZE / 8, SIZE / 2)), 0.0);
}

#[test]
fn skin_hair_and_clear_coat_answer_a_point_light() {
    let mut r = renderer();
    for look in [Look::Matte, Look::Skin, Look::Hair, Look::Coated] {
        let dark = level(&take(&mut r, &viewer(vec![ball(look)], vec![])));
        let lit = level(&take(
            &mut r,
            &viewer(vec![ball(look)], vec![bulb([0.5, -0.3, 1.5], 6.0)]),
        ));
        assert!(lit > dark + 1.0, "look {} {dark} {lit}", look as u32);
    }
}

fn peak(image: &[[u8; 4]]) -> u8 {
    image.iter().map(|p| p[2]).max().unwrap_or(0)
}

#[test]
fn a_clear_coat_adds_a_highlight_from_a_point_light() {
    let mut r = renderer();
    let mut shot = |look| {
        let light = bulb([0.0, 0.0, 2.0], 6.0);
        peak(&take(&mut r, &viewer(vec![ball(look)], vec![light])))
    };
    let (bare, coated) = (shot(Look::Rough), shot(Look::Coated));
    assert!(coated > bare.saturating_add(20), "{bare} {coated}");
}

#[test]
fn a_point_light_fades_across_its_range_by_its_softness() {
    let mut r = renderer();
    let mut shot = |softness| {
        let light = bulb([0.0, 0.0, 0.5], 2.0).softness(softness);
        take(&mut r, &viewer(vec![slab(1.5, -0.5)], vec![light]))
    };
    let (soft, steep) = (shot(1.0), shot(0.0));
    let row = |x| brightness(at(&soft, x, SIZE / 2));
    assert!(row(SIZE / 2) > row(SIZE / 4) && row(SIZE / 4) > row(SIZE / 8));
    assert!(level(&soft) > level(&steep) * 1.2);
}

#[test]
fn a_spot_fades_between_its_inner_and_outer_angle() {
    let mut r = renderer();
    let mut shot = |inner| {
        let light = bulb([0.0, 0.0, 1.0], 8.0).spot([0.0; 3], inner, 0.6);
        take(&mut r, &viewer(vec![slab(1.5, -0.5)], vec![light]))
    };
    let (soft, hard) = (shot(0.0), shot(0.6));
    assert!(level(&soft) > 0.0 && level(&hard) > level(&soft) * 1.3);
}

#[test]
fn a_spot_light_casts_a_shadow() {
    let mut r = renderer();
    let surfaces = || vec![ball(Look::Matte), slab(1.5, -0.6)];
    let spot = vec![lamp([0.0, 0.0, 2.0], 1.0)];
    let open = viewer(surfaces(), spot.clone());
    let open = open.clone().effects(Effects {
        shadows: false,
        ..open.effects
    });
    let bare = take(&mut r, &open);
    let shadowed = take(&mut r, &viewer(surfaces(), spot));
    let darker = bare
        .iter()
        .zip(&shadowed)
        .filter(|(a, b)| a[0] > b[0].saturating_add(20))
        .count();
    assert!(darker > 30, "{darker}");
}

#[test]
fn more_lights_than_the_draw_mask_has_bits_all_count() {
    let mut r = renderer();
    let mut lights = vec![bulb([9.0, 9.0, 9.0], 0.1); 130];
    lights[129] = bulb([0.0, 0.0, 0.5], 4.0);
    let many = take(&mut r, &viewer(vec![slab(1.5, -0.5)], lights));
    let one = take(
        &mut r,
        &viewer(vec![slab(1.5, -0.5)], vec![bulb([0.0, 0.0, 0.5], 4.0)]),
    );
    assert_eq!(difference(&many, &one), 0.0);
}

#[test]
fn panels_and_local_lights_share_one_table() {
    let mut r = renderer();
    let panel = AreaLight {
        position: [1.5, 0.0, 1.5],
        target: [0.0; 3],
        size: [0.5, 0.5],
        power: 6.0,
        colour: Color::WHITE,
    };
    let scene = || vec![ball(Look::Matte), slab(1.5, -0.5)];
    let lamp = bulb([-1.0, 0.0, 1.0], 4.0);
    let alone = level(&take(
        &mut r,
        &viewer(scene(), vec![]).area_lights(vec![panel]),
    ));
    let local = level(&take(&mut r, &viewer(scene(), vec![lamp])));
    let both = level(&take(
        &mut r,
        &viewer(scene(), vec![lamp]).area_lights(vec![panel]),
    ));
    assert!(
        alone > 0.0 && local > 0.0 && both > alone.max(local) + 1.0,
        "{alone} {local} {both}"
    );
}

#[test]
fn the_tracer_refuses_local_lights() {
    let shown = viewer(vec![ball(Look::Matte)], vec![bulb([0.0, 0.0, 2.0], 4.0)]);
    let traced = shown.trace(Some(Trace {
        samples: 1,
        bounces: 1,
        per_frame: 1,
    }));
    assert_eq!(
        traced.unsupported(),
        Some("point and spot lights do not support tracing preview")
    );
}
