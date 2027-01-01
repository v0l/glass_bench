use super::*;
use crate::finish_tests::{card, even_sky, flat, lamp, row, shot, viewer};
use crate::gpu_tests::{hairs, renderer};

const TEXELS: usize = 128;
const DOTS: usize = 3;
const LIFT: f32 = 0.01;
const DARK: u8 = 30;
const CLOSE: u32 = 256;
const PHONE: u32 = 48;

fn strands(alpha: AlphaMode, finish: Finish) -> ModelMaterial {
    ModelMaterial {
        pbr: Pbr {
            alpha,
            roughness: 0.6,
            ..Default::default()
        },
        finish,
        ..Default::default()
    }
}

fn skin() -> Surface<ModelMaterial> {
    let plain = strands(AlphaMode::Opaque, Finish::Plain);
    card(3.0, 0.0, [0.8, 0.6, 0.5], plain)
}

fn brow(z: f32) -> Surface<ModelMaterial> {
    Surface {
        texture: Some(0),
        ..card(1.0, z, [1.0; 3], strands(AlphaMode::Blend, Finish::HAIR))
    }
}

fn dotted(image: &Image) -> Surface<ModelMaterial> {
    let cells = TEXELS * DOTS;
    let half = 1.0 / cells as f32;
    let mut seed = 0x9E37_79B9u32;
    let mut chance = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let plain = strands(AlphaMode::Opaque, Finish::Plain);
    let dot = card(half, LIFT, [DARK as f32 / 255.0; 3], plain);
    let mut all = Surface {
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        ..dot.clone()
    };
    for at in 0..cells * cells {
        let (x, y) = (at % cells, at / cells);
        let opacity = image.rgba[(y / DOTS * TEXELS + x / DOTS) * 4 + 3] as f32 / 255.0;
        if chance() < opacity {
            let [x, y] = [x, y].map(|k| (k as f32 * 2.0 + 1.0) * half - 1.0);
            let moved = dot.positions.iter().map(|p| [p[0] + x, p[1] + y, p[2]]);
            all.positions.extend(moved);
            all.normals.extend(&dot.normals);
            all.uvs.extend(&dot.uvs);
        }
    }
    all
}

fn middle_light(renderer: &mut Renderer3d, viewer: &Viewer<ModelMaterial>, size: u32) -> f32 {
    light_within(renderer, viewer, [size; 2], [size / 8; 2])
}

fn light_within(
    renderer: &mut Renderer3d,
    viewer: &Viewer<ModelMaterial>,
    [width, height]: [u32; 2],
    [across, down]: [u32; 2],
) -> f32 {
    let image = renderer.render_rgba(viewer, width, height).unwrap();
    let pixels = image.as_chunks::<4>().0;
    let columns = width / 2 - across..width / 2 + across;
    (height / 2 - down..height / 2 + down)
        .flat_map(|y| columns.clone().map(move |x| (y * width + x) as usize))
        .map(|i| to_linear(pixels[i][1] as f32 / 255.0))
        .sum()
}

#[test]
fn a_blended_brow_darkens_skin_as_much_as_traced_strands_up_close_and_at_phone_size() {
    let mut renderer = renderer();
    if !renderer.traces() {
        return;
    }
    let trace = Trace {
        samples: 64,
        bounces: 4,
        per_frame: 32,
    };
    let effects = Effects {
        bloom: 0.0,
        tone: Tone::Neutral,
        ..Effects::HIGH
    };
    for peak in [255, 120] {
        let image = hairs(TEXELS, [DARK; 3], peak);
        for size in [CLOSE, PHONE] {
            let mut darkened = |surface, trace: Option<Trace>| {
                let mut light = |surfaces| {
                    let seen = viewer(surfaces, vec![image.clone()]).style(lamp(0.8, 0.05));
                    middle_light(&mut renderer, &seen.effects(effects).trace(trace), size)
                };
                1.0 - light(vec![skin(), surface]) / light(vec![skin()])
            };
            let truth = darkened(dotted(&image), Some(trace));
            let shown = darkened(brow(LIFT), None);
            println!("peak {peak}, {size} px: {shown:.3} against {truth:.3}");
            assert!(
                (shown / truth - 1.0).abs() < 0.2,
                "peak {peak}, {size} px: {shown} against {truth}"
            );
        }
    }
}

fn brow_image() -> Image {
    let mut image = hairs(TEXELS, [DARK; 3], 255);
    for (i, p) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let [x, y] = [i % TEXELS, i / TEXELS].map(|k| k as f32 * 2.0 / TEXELS as f32 - 1.0);
        let inside = (1.0 - x.hypot(y / 0.3)) * 2.5;
        p[3] = (p[3] as f32 * inside.clamp(0.0, 1.0)) as u8;
    }
    image
}

fn small(mut surface: Surface<ModelMaterial>, lift: f32) -> Surface<ModelMaterial> {
    const HALF: f32 = 0.025;
    for p in &mut surface.positions {
        *p = [p[0] * HALF, p[1] * HALF, lift];
    }
    surface
}

#[test]
fn a_brow_on_a_head_takes_as_much_sky_and_key_light_as_traced_strands() {
    const SPAN: f32 = 0.3;
    let mut renderer = renderer();
    if !renderer.traces() {
        return;
    }
    let trace = Trace {
        samples: 64,
        bounces: 4,
        per_frame: 32,
    };
    let effects = Effects {
        bloom: 0.0,
        tone: Tone::Neutral,
        ..Effects::HIGH
    };
    let image = brow_image();
    let mut sky = Lighting::PORTRAIT;
    sky.key.intensity = 0.0;
    sky.fill.intensity = 0.0;
    let mut key = Lighting::PORTRAIT;
    key.fill.intensity = 0.0;
    key.ambient = 0.0;
    let mut wrong = Vec::new();
    for (name, lighting, ortho) in [("sky", sky, false), ("key", key, true)] {
        for size in [[1920, 1080], [390, 844]] {
            let card = (size[0].min(size[1]) as f32 * 0.05 / SPAN / 2.0) as u32;
            for lift in [0.001, 0.004] {
                let mut darkened = |surface, trace: Option<Trace>| {
                    let mut light = |surfaces| {
                        let scene = Scene {
                            surfaces,
                            images: vec![image.clone()],
                            radius: 0.9,
                            ..Default::default()
                        };
                        let camera = Camera {
                            pitch: 1.5699,
                            yaw: 0.0,
                            ortho,
                            ..Camera::default()
                        }
                        .framed(&scene, [0.0; 3], SPAN / 1.15);
                        let style = Style {
                            lighting,
                            ..Style::default()
                        };
                        let seen = Viewer::new(std::sync::Arc::new(scene), camera).style(style);
                        let seen = seen.effects(effects).trace(trace);
                        light_within(&mut renderer, &seen, size, [card, card * 3 / 10])
                    };
                    1.0 - light(vec![skin(), surface]) / light(vec![skin()])
                };
                let truth = darkened(small(dotted(&image), lift), Some(trace));
                let shown = darkened(small(brow(LIFT), lift), None);
                println!(
                    "{name}, ortho {ortho}, {size:?} px, lift {lift}: {shown:.3} against {truth:.3}"
                );
                if (shown / truth - 1.0).abs() >= 0.2 {
                    wrong.push((name, ortho, size, lift, shown, truth));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:.3?}");
}

#[test]
fn skin_beside_a_solid_lock_of_hair_loses_as_much_sky_as_beside_a_solid_card() {
    let mut renderer = renderer();
    let mut style = lamp(0.8, 0.05);
    style.lighting.key.intensity = 0.0;
    style.lighting.ambient = 0.5;
    let effects = Effects {
        occlusion: true,
        occlusion_radius: 0.3,
        ..Effects::NONE
    };
    let size = CLOSE;
    let mut light = |alpha: Option<AlphaMode>| {
        let lock = alpha.map(|alpha| {
            let mut lock = brow(0.15);
            lock.material.pbr.alpha = alpha;
            for p in &mut lock.positions {
                p[0] = (p[0] - 1.0) * 0.05;
            }
            lock
        });
        let surfaces = [skin()].into_iter().chain(lock).collect();
        let image = flat(1, [DARK, DARK, DARK, 255]);
        let seen = viewer(surfaces, vec![image]).style(style).effects(effects);
        let image = renderer.render_rgba(&seen, size, size).unwrap();
        let row = (size / 2 * size + size / 2) as usize;
        let beside = &image.as_chunks::<4>().0[row + 6..row + 14];
        beside
            .iter()
            .map(|p| to_linear(p[1] as f32 / 255.0))
            .sum::<f32>()
    };
    let bare = light(None);
    let card = 1.0 - light(Some(AlphaMode::Opaque)) / bare;
    let hair = 1.0 - light(Some(AlphaMode::Blend)) / bare;
    println!("{hair:.3} against {card:.3}");
    assert!(card > 0.05, "{card}");
    assert!((hair / card - 1.0).abs() < 0.1, "{hair} against {card}");
}

#[test]
fn a_blended_brow_under_an_open_sky_darkens_skin_as_much_as_traced_strands() {
    let mut renderer = renderer();
    if !renderer.traces() {
        return;
    }
    let trace = Trace {
        samples: 128,
        bounces: 4,
        per_frame: 32,
    };
    let effects = Effects {
        bloom: 0.0,
        tone: Tone::Neutral,
        ..Effects::HIGH
    };
    for peak in [255, 120] {
        let image = hairs(TEXELS, [DARK; 3], peak);
        let mut darkened = |surface, trace: Option<Trace>| {
            let mut light = |surfaces| {
                let seen = viewer(surfaces, vec![image.clone()]).style(even_sky());
                middle_light(&mut renderer, &seen.effects(effects).trace(trace), CLOSE)
            };
            1.0 - light(vec![skin(), surface]) / light(vec![skin()])
        };
        let truth = darkened(dotted(&image), Some(trace));
        let shown = darkened(brow(LIFT), None);
        println!("open sky, peak {peak}: {shown:.3} against {truth:.3}");
        assert!(
            (shown / truth - 1.0).abs() < 0.2,
            "peak {peak}: {shown} against {truth}"
        );
    }
}

#[test]
fn a_thin_brow_on_a_head_keeps_its_shadow_under_a_wide_light() {
    let mut renderer = renderer();
    if !renderer.traces() {
        return;
    }
    let trace = Trace {
        samples: 128,
        bounces: 4,
        per_frame: 32,
    };
    let effects = Effects {
        bloom: 0.0,
        tone: Tone::Neutral,
        ..Effects::HIGH
    };
    let image = brow_image();
    for size in [CLOSE, 96] {
        for lift in [0.001, 0.002] {
            let mut darkened = |surface, trace: Option<Trace>| {
                let mut light = |surfaces| {
                    let mut seen = viewer(surfaces, vec![image.clone()]).style(lamp(0.6, 0.22));
                    seen.camera = seen.camera.framed(&seen.scene, [0.0; 3], 0.07);
                    middle_light(&mut renderer, &seen.effects(effects).trace(trace), size)
                };
                1.0 - light(vec![skin(), surface]) / light(vec![skin()])
            };
            let truth = darkened(small(dotted(&image), lift), Some(trace));
            let shown = darkened(small(brow(LIFT), lift), None);
            println!("{size} px, lift {lift}: {shown:.3} against {truth:.3}");
            assert!(
                (shown / truth - 1.0).abs() < 0.2,
                "{size} px, lift {lift}: {shown} against {truth}"
            );
        }
    }
}

#[test]
fn a_blended_brow_lying_on_skin_darkens_it_as_much_as_its_opacity_says() {
    let mut renderer = renderer();
    let mut unlit = lamp(0.8, 0.05);
    unlit.lighting.key.intensity = 0.0;
    let effects = Effects {
        shadows: true,
        shadow_size: 4096,
        soft_shadows: true,
        ..Effects::NONE
    };
    for peak in [255, 120, 60] {
        let image = hairs(TEXELS, [DARK; 3], peak);
        let mut light = |surfaces, style| {
            let seen = viewer(surfaces, vec![image.clone()]).style(style);
            middle_light(&mut renderer, &seen.effects(effects), CLOSE)
        };
        let lit = lamp(0.8, 0.05);
        let bare = light(vec![skin()], lit);
        let ambient = light(vec![skin()], unlit) / bare;
        let mut solid = brow(LIFT);
        solid.material.pbr.alpha = AlphaMode::Opaque;
        let hair = light(vec![skin(), solid], lit) / bare;
        let seen = viewer(vec![skin()], vec![]).view(point(CLOSE as f32, CLOSE as f32));
        let across = seen.dist / seen.focal * CLOSE as f32 / 4.0;
        let half = (across / 4.0 * TEXELS as f32).round() as usize;
        let middle = TEXELS / 2 - half..TEXELS / 2 + half;
        let kept = middle
            .clone()
            .flat_map(|y| middle.clone().map(move |x| (y * TEXELS + x) * 4 + 3))
            .map(|at| {
                let a = image.rgba[at] as f32 / 255.0;
                a * hair + (1.0 - a) * (ambient + (1.0 - ambient) * (1.0 - a))
            });
        let wanted = 1.0 - kept.sum::<f32>() / (4 * half * half) as f32;
        for lift in [0.001, 0.003] {
            let shown = 1.0 - light(vec![skin(), brow(lift)], lit) / bare;
            println!("peak {peak}, lift {lift}: {shown:.3} against {wanted:.3}");
            assert!(
                (shown / wanted - 1.0).abs() < 0.2,
                "peak {peak}, lift {lift}: {shown} against {wanted}"
            );
        }
    }
}

#[test]
fn skin_seen_through_hair_darkens_steadily_as_the_hair_gets_denser() {
    let mut renderer = renderer();
    let effects = Effects {
        bloom: 0.0,
        tone: Tone::Neutral,
        ..Effects::HIGH
    };
    let coarse: Vec<u8> = (0..=255).step_by(15).collect();
    let around_solid: Vec<u8> = (226..=234).collect();
    for (finish, lift) in [Finish::Plain, Finish::SKIN]
        .into_iter()
        .flat_map(|finish| [0.003, LIFT].map(|lift| (finish, lift)))
    {
        for (prepass, tiled) in [
            (When::Never, false),
            (When::Always, false),
            (When::Always, true),
        ] {
            renderer.assume_tiled(tiled);
            let rules = Culling {
                prepass,
                ..Culling::default()
            };
            let mut light = |opacity: u8| {
                let mut under = skin();
                under.material.finish = finish;
                let image = flat(1, [DARK, DARK, DARK, opacity]);
                let seen = viewer(vec![under, brow(lift)], vec![image])
                    .style(lamp(0.8, 0.05))
                    .effects(effects)
                    .culling(rules);
                middle_light(&mut renderer, &seen, PHONE)
            };
            let bare = light(0);
            for opacities in [&coarse, &around_solid] {
                let shares: Vec<f32> = opacities.iter().map(|o| light(*o) / bare).collect();
                assert!(
                    shares.is_sorted_by(|a, b| *b < a + 0.01),
                    "{finish:?}, lift {lift}, prepass {prepass:?}, tiled {tiled}: {shares:.3?}"
                );
            }
        }
    }
}

fn grain_under_a_card(style: Style, effects: Effects) -> f32 {
    let hair = Surface {
        texture: Some(0),
        ..card(3.0, 0.0, [0.6; 3], strands(AlphaMode::Blend, Finish::HAIR))
    };
    let mut above = card(
        0.5,
        0.5,
        [0.5; 3],
        strands(AlphaMode::Opaque, Finish::Plain),
    );
    for p in &mut above.positions {
        p[0] += 0.5;
    }
    let seen = viewer(vec![hair, above], vec![flat(1, [255; 4])]);
    let image = shot(&seen.style(style).effects(effects));
    let side = image.len().isqrt();
    let light = |x: usize, y: usize| to_linear(image[y * side + x][1] as f32 / 255.0);
    let rows = side * 3 / 8..side * 5 / 8;
    let open = light(2, side / 2);
    let spread = |x: usize| {
        let mean = rows.clone().map(|y| light(x, y)).sum::<f32>() / rows.len() as f32;
        let off = rows
            .clone()
            .map(|y| (light(x, y) - mean).powi(2))
            .sum::<f32>();
        (off / rows.len() as f32).sqrt() / open
    };
    (0..side).map(spread).fold(0.0, f32::max)
}

#[test]
fn hair_in_the_edge_of_a_soft_shadow_shows_little_grain() {
    let soft = Effects {
        shadows: true,
        soft_shadows: true,
        ..Effects::NONE
    };
    let grain = grain_under_a_card(lamp(std::f32::consts::FRAC_PI_4, 0.25), soft);
    assert!(grain > 0.0 && grain < 0.04, "{grain}");
}

#[test]
fn blended_hair_casts_as_much_shadow_as_its_opacity_says() {
    let shadow = |opacity: u8, layers: usize, soft_shadows| {
        let above = (0..layers).map(|layer| {
            let height = 0.5 + layer as f32 * 0.013;
            let mut above = brow(height);
            for uv in &mut above.uvs {
                uv[0] += layer as f32 * 0.37;
            }
            for p in &mut above.positions {
                p[0] = p[0] * 0.5 + 0.9 + height;
            }
            above
        });
        let surfaces = [skin()].into_iter().chain(above).collect();
        let effects = Effects {
            shadows: true,
            soft_shadows,
            ..Effects::NONE
        };
        let seen = viewer(surfaces, vec![flat(1, [255, 255, 255, opacity])]);
        let style = lamp(std::f32::consts::FRAC_PI_4, 0.25);
        let line = row(&shot(&seen.style(style).effects(effects)));
        let light = |x: usize| to_linear(line[x][1] as f32 / 255.0);
        let under = line.len() / 2 + line.len() / 4;
        let mean = (under - 6..under + 6).map(light).sum::<f32>() / 12.0;
        1.0 - mean / light(2)
    };
    for soft in [false, true] {
        let full = shadow(255, 1, soft);
        assert!(full > 0.3, "soft {soft}: {full}");
        for (opacity, layers) in [
            (0, 1),
            (64, 1),
            (128, 1),
            (192, 1),
            (64, 2),
            (128, 2),
            (64, 4),
        ] {
            let share = shadow(opacity, layers, soft) / full;
            let wanted = 1.0 - (1.0 - opacity as f32 / 255.0).powi(layers as i32);
            println!("soft {soft}, {layers} of opacity {opacity}: {share:.2} for {wanted:.2}");
            assert!(
                (share - wanted).abs() < 0.12,
                "soft {soft}: {share} for {wanted}"
            );
        }
    }
}
