use super::*;
use crate::gpu_tests::{hairs, renderer};

const SIZE: u32 = 128;

fn material(finish: Finish, roughness: f32) -> ModelMaterial {
    ModelMaterial {
        finish,
        pbr: Pbr {
            roughness,
            ..Default::default()
        },
        ..Default::default()
    }
}

fn ball(centre: V3, radius: f32, colour: V3, material: ModelMaterial) -> Surface<ModelMaterial> {
    let (rows, columns) = (48, 96);
    let turn = |r: usize, c: usize| [c as f32 / columns as f32, r as f32 / rows as f32];
    let uvs: Vec<[f32; 2]> = (0..rows)
        .flat_map(|r| (0..columns).map(move |c| (r, c)))
        .flat_map(|(r, c)| {
            [(0, 0), (1, 0), (1, 1), (0, 0), (1, 1), (0, 1)].map(|(y, x)| turn(r + y, c + x))
        })
        .collect();
    let normals: Vec<V3> = uvs
        .iter()
        .map(|[u, v]| {
            let (st, ct) = (v * std::f32::consts::PI).sin_cos();
            let (sp, cp) = (u * std::f32::consts::TAU).sin_cos();
            [st * cp, st * sp, ct]
        })
        .collect();
    Surface {
        positions: normals
            .iter()
            .map(|n| add(centre, scale(*n, radius)))
            .collect(),
        normals,
        uvs,
        colour,
        material,
        ..Default::default()
    }
}

pub(crate) fn card(
    half: f32,
    z: f32,
    colour: V3,
    material: ModelMaterial,
) -> Surface<ModelMaterial> {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let picked = [0, 1, 2, 0, 2, 3].map(|i| corners[i]);
    Surface {
        positions: picked.map(|(x, y)| [x * half, y * half, z]).to_vec(),
        normals: vec![[0.0, 0.0, 1.0]; 6],
        uvs: picked.map(|(x, y)| [x * 0.5 + 0.5, 0.5 - y * 0.5]).to_vec(),
        colour,
        material,
        ..Default::default()
    }
}

pub(crate) fn viewer(
    surfaces: Vec<Surface<ModelMaterial>>,
    images: Vec<Image>,
) -> Viewer<ModelMaterial> {
    let scene = Scene {
        surfaces,
        images,
        radius: 1.0,
        ..Default::default()
    };
    let camera = Camera {
        pitch: 1.5699,
        yaw: 0.0,
        ..Camera::default()
    };
    Viewer::new(Arc::new(scene), camera)
}

pub(crate) fn lamp(elevation: f32, spread: f32) -> Style {
    let mut lighting = Lighting {
        ambient: 0.05,
        follow: false,
        ..Lighting::STUDIO
    };
    lighting.key = Light {
        azimuth: 0.0,
        elevation,
        intensity: 0.8,
        spread,
        ..Light::KEY
    };
    lighting.fill.intensity = 0.0;
    Style {
        lighting,
        ..Style::default()
    }
}

pub(crate) fn shot(viewer: &Viewer<ModelMaterial>) -> Vec<[u8; 4]> {
    let bytes = renderer().render_rgba(viewer, SIZE, SIZE).unwrap();
    bytes.as_chunks::<4>().0.to_vec()
}

pub(crate) fn row(image: &[[u8; 4]]) -> Vec<[u8; 4]> {
    let first = (SIZE / 2 * SIZE) as usize;
    image[first..first + SIZE as usize].to_vec()
}

fn changed(a: &[[u8; 4]], b: &[[u8; 4]]) -> usize {
    a.iter()
        .zip(b)
        .filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 3))
        .count()
}

#[test]
fn scattered_light_softens_and_reddens_the_edge_of_the_dark_side() {
    let skin = material(
        Finish::Skin {
            scatter: 0.5,
            detail: 0.0,
            detail_size: 1.0,
        },
        0.6,
    );
    let lit = viewer(vec![ball([0.0; 3], 1.0, [0.8; 3], skin)], vec![]).style(lamp(0.0, 0.05));
    let with = |scatter| {
        row(&shot(&lit.clone().effects(Effects {
            scatter,
            ..Effects::NONE
        })))
    };
    let (hard, soft) = (with(0), with(25));
    let bleed = |row: &[[u8; 4]]| {
        row.iter()
            .map(|p| p[0].saturating_sub(p[2]) as u32)
            .max()
            .unwrap()
    };
    assert!(bleed(&hard) < 3, "{}", bleed(&hard));
    assert!(bleed(&soft) > 12, "{}", bleed(&soft));
}

#[test]
fn a_plain_surface_ignores_every_skin_setting() {
    let plain = material(Finish::Plain, 0.4);
    let ball = ball([0.0; 3], 1.0, [0.8, 0.5, 0.4], plain);
    let plain = viewer(vec![ball], vec![]).style(lamp(0.6, 0.05));
    let with = |scatter, detail| {
        shot(&plain.clone().effects(Effects {
            scatter,
            detail,
            ..Effects::NONE
        }))
    };
    assert_eq!(with(0, false), with(25, true));
}

#[test]
fn skin_detail_breaks_up_the_highlight() {
    let skin = material(
        Finish::Skin {
            scatter: 0.0,
            detail: 1.0,
            detail_size: 0.5,
        },
        0.4,
    );
    let lit = viewer(vec![ball([0.0; 3], 1.0, [0.6; 3], skin)], vec![]).style(lamp(0.9, 0.05));
    let with = |detail| {
        shot(&lit.clone().effects(Effects {
            detail,
            ..Effects::NONE
        }))
    };
    assert!(changed(&with(false), &with(true)) > 400);
}

#[test]
fn an_eye_carries_a_small_bright_glint_a_rough_ball_does_not() {
    let brightest = |finish| {
        let eye = ball([0.0; 3], 1.0, [0.1; 3], material(finish, 0.8));
        let lit = viewer(vec![eye], vec![]).style(lamp(1.1, 0.02));
        let image = shot(&lit.effects(Effects::NONE));
        image.iter().map(|p| p[1]).max().unwrap()
    };
    let (rough, wet) = (brightest(Finish::Plain), brightest(Finish::EYE));
    assert!(wet > rough.saturating_add(60), "wet {wet} rough {rough}");
}

#[test]
fn the_hair_highlight_turns_with_the_strands() {
    let with = |strand| {
        let hair = material(Finish::Hair { strand }, 0.35);
        let ball = ball([0.0; 3], 1.0, [0.12, 0.07, 0.05], hair);
        let lit = viewer(vec![ball], vec![]).style(lamp(1.0, 0.05));
        shot(&lit.effects(Effects::NONE))
    };
    assert!(changed(&with([0.0, 1.0]), &with([1.0, 0.0])) > 1000);
}

fn fading() -> Image {
    Image {
        width: 64,
        height: 64,
        rgba: (0..64 * 64)
            .flat_map(|i| [255, 255, 255, ((i % 64) * 4) as u8])
            .collect(),
    }
}

pub(crate) fn flat(size: usize, rgba: [u8; 4]) -> Image {
    Image {
        width: size,
        height: size,
        rgba: rgba.repeat(size * size),
    }
}

fn brow() -> Image {
    hairs(128, [255; 3], 255)
}

fn tested(alpha: AlphaMode, finish: Finish, tiles: f32) -> ModelMaterial {
    ModelMaterial {
        pbr: Pbr {
            alpha,
            uv_transform: [tiles, tiles, 0.0, 0.0],
            ..Default::default()
        },
        tinted: true,
        finish,
        ..Default::default()
    }
}

fn drawn(surfaces: Vec<Surface<ModelMaterial>>, images: Vec<Image>) -> Vec<[u8; 4]> {
    let mut style = lamp(1.2, 0.05);
    style.lighting.key.intensity = 0.0;
    style.lighting.ambient = 1.0;
    let seen = viewer(surfaces, images).style(style);
    shot(&seen.effects(Effects::NONE))
}

fn textured(material: ModelMaterial) -> Surface<ModelMaterial> {
    Surface {
        texture: Some(0),
        ..card(1.0, 0.0, [1.0; 3], material)
    }
}

fn share_shown(alpha: AlphaMode, finish: Finish, tiles: f32) -> f32 {
    let picture = |image| drawn(vec![textured(tested(alpha, finish, tiles))], vec![image]);
    let none = picture(flat(512, [0; 4]));
    let added = |image| {
        let shown = picture(image);
        let gained = shown.iter().zip(&none).map(|(a, b)| {
            let light = |p: &[u8; 4]| to_linear(p[0] as f32 / 255.0);
            light(a) - light(b)
        });
        gained.sum::<f32>()
    };
    added(brow()) / added(flat(512, [255; 4]))
}
#[test]
fn thin_strands_do_not_vanish_with_distance() {
    for (alpha, finish, may_thicken) in [
        (AlphaMode::Mask { cutoff: 0.5 }, Finish::Plain, false),
        (AlphaMode::Mask { cutoff: 0.35 }, Finish::HAIR, true),
        (AlphaMode::Blend, Finish::Plain, false),
        (AlphaMode::Blend, Finish::HAIR, false),
    ] {
        let near = share_shown(alpha, finish, 1.0);
        for tiles in [4.0, 8.0, 16.0] {
            let far = share_shown(alpha, finish, tiles);
            eprintln!("{alpha:?} {finish:?} {tiles}: {far} against {near}");
            assert!(
                far > near - 0.02 && (may_thicken || far < near + 0.02),
                "{alpha:?} {finish:?}, {tiles} tiles: {far} against {near}"
            );
        }
    }
}

#[test]
fn blended_hair_hides_as_much_from_far_as_a_plain_blend() {
    let hidden = |finish, tiles| {
        let picture = |image| {
            let mut front = textured(tested(AlphaMode::Blend, finish, tiles));
            front.colour = [0.0; 3];
            front.positions.iter_mut().for_each(|p| p[2] = 0.5);
            let wall = card(1.5, 0.0, [0.5; 3], material(Finish::Plain, 1.0));
            drawn(vec![wall, front], vec![image])
        };
        let light = |shown: Vec<[u8; 4]>| -> f32 {
            let of = |p: &[u8; 4]| to_linear(p[0] as f32 / 255.0);
            shown.iter().map(of).sum()
        };
        let bare = light(picture(flat(512, [0; 4])));
        (bare - light(picture(brow()))) / (bare - light(picture(flat(512, [255; 4]))))
    };
    for tiles in [1.0, 4.0, 8.0, 16.0] {
        let (plain, hair) = (hidden(Finish::Plain, tiles), hidden(Finish::HAIR, tiles));
        println!("{tiles} tiles: hair hides {hair}, plain {plain}");
        assert!(
            (hair - plain).abs() < 0.02,
            "{tiles} tiles: {hair} against {plain}"
        );
    }
}

#[test]
fn an_image_shared_by_two_cutoffs_serves_each() {
    let soft = || hairs(512, [255; 3], 220);
    let part = |cutoff, x: f32| {
        let material = tested(AlphaMode::Mask { cutoff }, Finish::Plain, 8.0);
        let mut surface = textured(material);
        for p in &mut surface.positions {
            p[0] = p[0] * 0.5 + x;
        }
        surface
    };
    let (low, high) = (part(0.3, -0.5), part(0.7, 0.5));
    let both = drawn(vec![low.clone(), high.clone()], vec![soft()]);
    for (alone, columns) in [(low, 0..SIZE / 2), (high, SIZE / 2..SIZE)] {
        let alone = drawn(vec![alone], vec![soft()]);
        for y in 0..SIZE {
            for x in columns.clone() {
                let at = (y * SIZE + x) as usize;
                assert_eq!(both[at], alone[at], "{x}, {y}");
            }
        }
    }
}

#[test]
fn an_explicit_image_keeps_the_mips_it_brought() {
    let levels = (0..9)
        .map(|level| {
            let rgba = if level == 0 {
                [255, 0, 0, 255]
            } else {
                [0, 255, 0, 255]
            };
            flat(256 >> level, rgba)
        })
        .collect();
    let mask = AlphaMode::Mask { cutoff: 0.5 };
    let mut scene = Scene {
        surfaces: vec![textured(tested(mask, Finish::Plain, 8.0))],
        images: vec![flat(256, [255, 0, 0, 255])],
        radius: 1.0,
        ..Default::default()
    };
    scene
        .explicit_images
        .insert(0, ExplicitImage::new(levels, ImageEncoding::Srgb).unwrap());
    let camera = Camera {
        pitch: 1.5699,
        yaw: 0.0,
        ..Camera::default()
    };
    let seen = Viewer::new(Arc::new(scene), camera).style(lamp(1.2, 0.05));
    let middle = shot(&seen.effects(Effects::NONE))[(SIZE / 2 * SIZE + SIZE / 2) as usize];
    assert!(middle[1] > middle[0].saturating_add(40), "{middle:?}");
}

#[test]
fn blended_hair_cards_hide_what_is_behind_them_in_any_order() {
    let red = Surface {
        texture: Some(0),
        ..card(
            1.0,
            0.5,
            [1.0; 3],
            ModelMaterial {
                pbr: Pbr {
                    alpha: AlphaMode::Blend,
                    roughness: 0.6,
                    ..Default::default()
                },
                tinted: true,
                finish: Finish::HAIR,
                ..Default::default()
            },
        )
    };
    let behind = Surface {
        colour: [0.0, 0.9, 0.0],
        positions: red.positions.iter().map(|p| [p[0], p[1], 0.0]).collect(),
        ..red.clone()
    };
    let front = Surface {
        colour: [0.9, 0.0, 0.0],
        ..red
    };
    let style = lamp(1.2, 0.05);
    let picture = |surfaces| {
        let hair = viewer(surfaces, vec![fading()]);
        row(&shot(&hair.style(style).effects(Effects::NONE)))
    };
    let near_first = picture(vec![front.clone(), behind.clone()]);
    let far_first = picture(vec![behind, front]);
    let x = SIZE as usize * 3 / 4;
    for shown in [near_first[x], far_first[x]] {
        assert!(shown[0] > shown[1].saturating_add(20), "{shown:?}");
    }
    let levels: std::collections::BTreeSet<u8> = near_first.iter().map(|p| p[0]).collect();
    assert!(levels.len() > 8, "the edge fades over {levels:?}");
}

#[test]
fn hair_looks_the_same_whether_or_not_its_depth_was_drawn_first() {
    let strands = |z: f32, colour| Surface {
        texture: Some(0),
        ..card(
            1.0,
            z,
            colour,
            ModelMaterial {
                pbr: Pbr {
                    alpha: AlphaMode::Mask { cutoff: 0.35 },
                    roughness: 0.5,
                    ..Default::default()
                },
                finish: Finish::HAIR,
                ..Default::default()
            },
        )
    };
    let mut cards: Vec<_> = (0..6)
        .map(|i| {
            let share = i as f32 / 5.0;
            strands(share * 0.5, [share, 0.4, 1.0 - share])
        })
        .collect();
    cards.push(card(0.5, 0.2, [0.9; 3], material(Finish::Plain, 0.8)));
    let hair = viewer(cards, vec![fading()]).style(lamp(1.2, 0.05));
    let drawn = |prepass, tiled| {
        let mut renderer = renderer();
        renderer.assume_tiled(tiled);
        let rules = Culling {
            prepass,
            ..Culling::default()
        };
        let viewer = hair.clone().culling(rules);
        let image = renderer.render_rgba(&viewer, SIZE, SIZE).unwrap();
        assert_eq!(renderer.last_drawn().prepass, prepass == When::Always);
        image.as_chunks::<4>().0.to_vec()
    };
    let plain = drawn(When::Never, false);
    for tiled in [false, true] {
        let off = changed(&plain, &drawn(When::Always, tiled));
        assert!(off <= SIZE as usize, "tiled {tiled}: {off} pixels differ");
    }
}

const FAN: usize = 8;

fn fan(alpha: AlphaMode, order: &[usize]) -> Viewer<ModelMaterial> {
    let cards: Vec<_> = (0..FAN)
        .map(|i| {
            let share = i as f32 / (FAN - 1) as f32;
            let mut one = card(
                1.0,
                share * 0.6,
                [share, 0.4, 1.0 - share],
                ModelMaterial::default(),
            );
            for p in &mut one.positions {
                p[0] += share * 0.5 - 0.25;
            }
            one
        })
        .collect();
    let mut hair = Surface {
        texture: Some(0),
        material: ModelMaterial {
            pbr: Pbr {
                alpha,
                roughness: 0.6,
                ..Default::default()
            },
            tinted: true,
            finish: Finish::HAIR,
            ..Default::default()
        },
        ..Default::default()
    };
    for i in order {
        let one = &cards[*i];
        hair.positions.extend(&one.positions);
        hair.normals.extend(&one.normals);
        hair.uvs.extend(&one.uvs);
        hair.colours.extend([one.colour; 6]);
    }
    viewer(vec![hair], vec![fading()]).style(lamp(1.2, 0.05))
}

pub(crate) fn hair_ignores_card_order(renderer: &mut Renderer3d) {
    let sorted: Vec<usize> = (0..FAN).collect();
    let reversed: Vec<usize> = (0..FAN).rev().collect();
    let shuffled: Vec<usize> = (0..FAN).map(|i| (i * 5 + 3) % FAN).collect();
    for alpha in [AlphaMode::Blend, AlphaMode::Mask { cutoff: 0.35 }] {
        for (prepass, tiled) in [
            (When::Never, false),
            (When::Always, false),
            (When::Always, true),
        ] {
            renderer.assume_tiled(tiled);
            let mut drawn = |order: &[usize]| {
                let rules = Culling {
                    prepass,
                    ..Culling::default()
                };
                let hair = fan(alpha, order).culling(rules).effects(Effects::NONE);
                let image = renderer.render_rgba(&hair, SIZE, SIZE).unwrap();
                image.as_chunks::<4>().0.to_vec()
            };
            let wanted = drawn(&sorted);
            let colours: std::collections::BTreeSet<_> = row(&wanted).into_iter().collect();
            assert!(colours.len() > 16, "only {} colours", colours.len());
            for order in [&reversed, &shuffled] {
                let off = changed(&wanted, &drawn(order));
                assert_eq!(
                    off, 0,
                    "{alpha:?}, prepass {prepass:?}, tiled {tiled}, order {order:?}"
                );
            }
        }
    }
}

#[test]
fn hair_looks_the_same_whatever_order_its_cards_are_in() {
    hair_ignores_card_order(&mut renderer());
}

#[test]
fn a_blended_hair_card_covers_as_much_as_its_opacity_says() {
    let blue = |opacity: u8| {
        let image = Image {
            width: 1,
            height: 1,
            rgba: vec![255, 255, 255, opacity],
        };
        let pbr = Pbr {
            alpha: AlphaMode::Blend,
            roughness: 0.6,
            ..Default::default()
        };
        let hair = ModelMaterial {
            pbr,
            tinted: true,
            finish: Finish::HAIR,
            ..Default::default()
        };
        let one = Surface {
            texture: Some(0),
            ..card(1.0, 0.0, [0.0, 0.0, 1.0], hair)
        };
        let lit = viewer(vec![one], vec![image]).style(lamp(1.2, 0.05));
        row(&shot(&lit.effects(Effects::NONE)))[SIZE as usize / 2][2]
    };
    let shades: Vec<u8> = (0..=8).map(|i| blue((i * 255 / 8) as u8)).collect();
    assert!(shades.is_sorted_by(|a, b| a < b), "{shades:?}");
}

fn penumbra(height: f32) -> f32 {
    let grey = material(Finish::Plain, 1.0);
    let mut blocker = card(0.5, height, [0.8; 3], grey);
    for p in &mut blocker.positions {
        p[0] += 0.9 + height;
    }
    let lit = viewer(vec![card(3.0, 0.0, [0.8; 3], grey), blocker], vec![]);
    let effects = Effects {
        shadows: true,
        soft_shadows: true,
        ..Effects::NONE
    };
    let style = lamp(std::f32::consts::FRAC_PI_4, 0.25);
    let line = row(&shot(&lit.style(style).effects(effects)));
    let open = line[2][0] as f32;
    let dark = line.iter().map(|p| p[0]).min().unwrap() as f32;
    let crossing = |share: f32| {
        let level = dark + (open - dark) * share;
        let at = line.iter().position(|p| (p[0] as f32) < level).unwrap();
        let (before, after) = (line[at - 1][0] as f32, line[at][0] as f32);
        at as f32 - (level - after) / (before - after)
    };
    crossing(0.1) - crossing(0.9)
}

#[test]
fn a_shadow_is_sharp_at_the_contact_and_soft_far_from_it() {
    let (near, far) = (penumbra(0.05), penumbra(0.6));
    assert!(far > near + 3.0, "near {near} px, far {far} px");
}

fn light_of(p: &[u8; 4]) -> f32 {
    to_linear(p[1] as f32 / 255.0)
}

fn even_sky() -> Style {
    let mut style = lamp(1.2, 0.05);
    style.lighting.key.intensity = 0.0;
    style.lighting.ambient = 0.6;
    style.lighting.sky = Color::WHITE;
    style.lighting.ground = Color::WHITE;
    style
}

#[test]
fn a_surface_turning_away_from_the_eye_keeps_its_light() {
    for finish in [Finish::Plain, Finish::SKIN] {
        let light = |lean: f32| {
            let mut turned = card(3.0, 0.0, [0.5; 3], material(finish, 0.6));
            let (across, up) = lean.to_radians().sin_cos();
            turned.normals.fill([0.0, across, up]);
            let seen = viewer(vec![turned], vec![]).style(even_sky());
            let line = row(&shot(&seen.effects(Effects::NONE)));
            light_of(&line[SIZE as usize / 2])
        };
        let facing = light(0.0);
        for lean in [60.0, 75.0, 85.0, 89.0] {
            let turned = light(lean);
            println!("{finish:?}, {lean} degrees: {turned} against {facing}");
            assert!(
                turned > facing * 0.8,
                "{finish:?}, {lean} degrees: {turned} against {facing}"
            );
        }
    }
}

#[test]
fn a_roof_blocks_as_much_sky_as_traced_light_says() {
    let mut renderer = renderer();
    if !renderer.traces() {
        return;
    }
    let grey = material(Finish::Plain, 1.0);
    let mut roof = card(1.5, 0.8, [0.02; 3], grey);
    roof.positions.iter_mut().for_each(|p| p[0] += 1.6);
    let scene = |roofed: bool| {
        let floor = card(3.0, 0.0, [0.4; 3], grey);
        let surfaces = if roofed {
            vec![floor, roof.clone()]
        } else {
            vec![floor]
        };
        viewer(surfaces, vec![]).style(even_sky())
    };
    let trace = Trace {
        samples: 256,
        bounces: 2,
        per_frame: 64,
    };
    let mut kept = |trace: Option<Trace>, sky_shadows| {
        let effects = Effects {
            sky_shadows,
            ..Effects::NONE
        };
        let mut light = |roofed| {
            let seen = scene(roofed).effects(effects).trace(trace);
            let bytes = renderer.render_rgba(&seen, SIZE, SIZE).unwrap();
            let line = row(bytes.as_chunks::<4>().0);
            let near = SIZE as usize * 7 / 16;
            line[near - 4..near + 4].iter().map(light_of).sum::<f32>()
        };
        light(true) / light(false)
    };
    let truth = kept(Some(trace), false);
    let shown = kept(None, true);
    let open = kept(None, false);
    println!("traced {truth}, shown {shown}, without {open}");
    assert!(truth < 0.85 && open > 0.98, "{truth} and {open}");
    assert!((shown - truth).abs() < 0.08, "{shown} against {truth}");
}

#[test]
fn a_masked_hair_edge_fades_in_without_a_step() {
    let mut style = lamp(1.2, 0.05);
    style.lighting.key.intensity = 0.0;
    style.lighting.ambient = 1.0;
    let hair = tested(AlphaMode::Mask { cutoff: 0.35 }, Finish::HAIR, 1.0);
    let mut strands = textured(hair);
    strands.colour = [0.0; 3];
    strands.positions.iter_mut().for_each(|p| p[2] = 0.5);
    let wall = card(3.0, 0.0, [0.8; 3], material(Finish::Plain, 1.0));
    let seen = viewer(vec![wall, strands], vec![fading()]).style(style);
    let line = row(&shot(&seen.effects(Effects::NONE)));
    let lights: Vec<f32> = line.iter().map(light_of).collect();
    println!("{lights:.3?}");
    let (low, high) = lights
        .iter()
        .fold((f32::MAX, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
    let first = lights.iter().position(|v| *v < high * 0.97).unwrap();
    let last = lights.iter().position(|v| *v <= low + 0.02).unwrap();
    let steps = lights[first..=last].windows(2).map(|w| (w[0] - w[1]).abs());
    let widest = steps.fold(0.0f32, f32::max) / (high - low);
    println!("widest step {widest} over {} px", last - first);
    assert!(widest < 0.3, "{widest}");
}

#[test]
fn skin_in_a_slit_between_hair_stays_in_their_shadow() {
    let mut skin = card(3.0, 0.0, [0.8, 0.6, 0.5], material(Finish::SKIN, 0.6));
    skin.normals.iter_mut().for_each(|n| *n = [0.0, 0.0, 1.0]);
    let solid = |from: f32, to: f32| {
        let hair = tested(AlphaMode::Mask { cutoff: 0.35 }, Finish::HAIR, 1.0);
        let mut strands = textured(hair);
        strands.colour = [0.02; 3];
        for p in &mut strands.positions {
            p[0] = if p[0] < 0.0 { from } else { to };
            p[2] = 0.3;
        }
        strands
    };
    let slit = |gap: f32| {
        let style = lamp(std::f32::consts::FRAC_PI_4, 0.05);
        let surfaces = vec![skin.clone(), solid(-1.0, 0.0), solid(gap, 1.0)];
        let seen = viewer(surfaces, vec![flat(1, [255; 4])]).style(style);
        let effects = Effects {
            bloom: 0.0,
            ..Effects::HIGH
        };
        let line = row(&shot(&seen.effects(effects)));
        let middle = SIZE as usize / 2;
        let span = &line[middle - 2..middle + 8];
        println!("{:.3?}", span.iter().map(light_of).collect::<Vec<_>>());
        span.iter().map(light_of).fold(0.0f32, f32::max)
    };
    for gap in [0.02, 0.03, 0.05] {
        let (lit, hair) = (slit(gap), slit(0.0));
        println!("gap {gap}: {lit} against {hair} on the hair");
        assert!(lit < hair + 0.02, "gap {gap}: {lit} against {hair}");
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct SkyKeyed {
    hair: bool,
    cut: bool,
}

impl Material for SkyKeyed {
    fn shader(&self) -> Option<&'static str> {
        Some(
            "fn material(p: MaterialPoint) -> MaterialPoint {
                let sky = reflected_light(vec3<f32>(0.0, 0.0, 1.0), 0.25);
                let lit = split_sum(0.5, 0.25).x * shadowed(p.position, p.normal, p.position.xy);
                if sky.g + lit < p.params.x {
                    discard;
                }
                return p;
            }",
        )
    }

    fn shader_params(&self) -> [f32; 4] {
        [if self.cut { 1e9 } else { -1.0 }, 0.0, 0.0, 0.0]
    }

    fn finish(&self) -> Finish {
        if self.hair {
            Finish::Hair { strand: [0.0, 1.0] }
        } else {
            Finish::Plain
        }
    }
}

#[test]
fn a_material_that_samples_the_environment_runs_in_every_pass() {
    for hair in [false, true] {
        let drawn = |cut| {
            let of = |half, z| {
                let plain = card(half, z, [0.8; 3], ModelMaterial::default());
                Surface {
                    positions: plain.positions,
                    normals: plain.normals,
                    uvs: plain.uvs,
                    colour: plain.colour,
                    material: SkyKeyed { hair, cut },
                    ..Default::default()
                }
            };
            let scene = Scene {
                surfaces: vec![of(3.0, 0.0), of(0.3, 0.4)],
                radius: 1.0,
                ..Default::default()
            };
            let camera = Camera {
                pitch: 1.5699,
                yaw: 0.0,
                ..Camera::default()
            };
            let viewer = Viewer::new(Arc::new(scene), camera)
                .style(lamp(0.9, 0.1))
                .effects(Effects {
                    shadows: true,
                    soft_shadows: true,
                    contact_shadows: 0.5,
                    occlusion: true,
                    scatter: 25,
                    ..Effects::NONE
                });
            let bytes = renderer().render_rgba(&viewer, SIZE, SIZE).unwrap();
            bytes.as_chunks::<4>().0.to_vec()
        };
        let (kept, cut) = (drawn(false), drawn(true));
        assert!(changed(&kept, &cut) > 100, "hair {hair}");
    }
}

#[test]
fn a_contact_shadow_darkens_only_near_the_touching_edge() {
    let grey = material(Finish::Plain, 1.0);
    let lit = viewer(
        vec![
            card(3.0, 0.0, [0.8; 3], grey),
            ball([0.0, 0.0, 0.1], 0.2, [0.8; 3], grey),
        ],
        vec![],
    )
    .style(lamp(0.5, 0.05));
    let with = |contact_shadows| {
        shot(&lit.clone().effects(Effects {
            contact_shadows,
            ..Effects::NONE
        }))
    };
    let (without, touching) = (with(0.0), with(0.2));
    let darker = touching
        .iter()
        .zip(&without)
        .filter(|(a, b)| a[1].saturating_add(10) < b[1])
        .count();
    let most = (SIZE * SIZE) as usize / 8;
    assert!((20..most).contains(&darker), "{darker}");
}

#[test]
fn a_lens_keeps_its_focus_sharp_and_blurs_the_rest() {
    let grey = material(Finish::Plain, 1.0);
    let edge = |z: f32, focus: f32| {
        let mut half = card(1.0, z, [0.9; 3], grey);
        for p in &mut half.positions {
            p[0] += 1.0;
        }
        let mut lit = viewer(vec![half], vec![]).style(lamp(1.4, 0.05));
        lit.camera.ortho = false;
        let line = row(&shot(&lit.effects(Effects::NONE.focused(0.4, focus))));
        let (low, high) = (line[4][0], line[SIZE as usize * 3 / 4][0]);
        line.iter()
            .filter(|p| p[0] > low + 8 && p[0] < high - 8)
            .count()
    };
    let distance = DISTANCE;
    let (sharp, blurred) = (edge(0.0, distance), edge(-1.0, distance * 0.4));
    assert!(sharp <= 4, "{sharp}");
    assert!(blurred >= sharp + 4, "sharp {sharp} blurred {blurred}");
}

#[test]
fn the_filmic_curve_keeps_the_asked_background_and_every_level_draws() {
    let skin = ball([0.0; 3], 0.5, [0.8, 0.6, 0.5], material(Finish::SKIN, 0.5));
    let lit = viewer(vec![skin], vec![]).style(lamp(0.8, 0.1));
    let wanted = rgb(BACKGROUND).map(|c| (c * 255.0).round() as u8);
    let mut seen = Vec::new();
    for (name, effects) in Effects::LEVELS {
        assert_eq!(effects.tone, Tone::Filmic);
        let image = shot(&lit.clone().effects(effects));
        let corner = image[0];
        for k in 0..3 {
            assert!(corner[k].abs_diff(wanted[k]) <= 1, "{name}: {corner:?}");
        }
        let middle = image[(SIZE * SIZE / 2 + SIZE / 2) as usize];
        assert!(middle[0] > 80, "{name}: {middle:?}");
        seen.push(image);
    }
    assert!(changed(&seen[0], &seen[2]) > 100);
}

#[test]
fn supersampled_occlusion_darkens_a_crease_as_much_as_one_sample_does() {
    let wall = card(1.0, 0.0, [0.8; 3], material(Finish::Plain, 1.0));
    let step = ball([0.0; 3], 0.4, [0.8; 3], material(Finish::Plain, 1.0));
    let mut style = lamp(1.4, 0.0);
    style.lighting.ambient = 0.8;
    let crease = viewer(vec![wall, step], Vec::new()).style(style);
    let light = |supersample, occlusion| {
        let effects = Effects {
            supersample,
            occlusion,
            occlusion_radius: 0.4,
            ..Effects::NONE
        };
        let image = shot(&crease.clone().effects(effects));
        image.iter().map(|p| p[0] as f64).sum::<f64>() / image.len() as f64
    };
    let darkened = [1, 2].map(|each| light(each, false) - light(each, true));
    let apart = (darkened[0] - darkened[1]).abs() / darkened[0];
    assert!(darkened[0] > 0.2 && apart < 0.35, "{darkened:?}");
}

#[test]
fn supersampling_keeps_the_size_and_adds_steps_to_an_edge() {
    let wheel = viewer(
        vec![ball([0.0; 3], 0.8, [0.9; 3], material(Finish::Plain, 1.0))],
        vec![],
    )
    .style(lamp(1.5, 0.05));
    let levels = |supersample| {
        let image = shot(&wheel.clone().effects(Effects {
            supersample,
            ..Effects::NONE
        }));
        assert_eq!(image.len(), (SIZE * SIZE) as usize);
        image
    };
    let (one, two) = (levels(1), levels(2));
    assert!(changed(&one, &two) > 40);
    let middle = (SIZE * SIZE / 2 + SIZE / 2) as usize;
    assert!(one[middle][0].abs_diff(two[middle][0]) <= 2);
}
