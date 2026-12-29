use super::Image;

pub const SCATTER_RADIUS: f32 = 0.008;
pub const PORE_TILE: f32 = 0.022;
const PORE_CELLS: usize = 22;
const PORE_SIDE: usize = 256;
const FLOW_BLOCK: usize = 8;
const FLOW_SMOOTHING: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Finish {
    #[default]
    Plain,
    Skin {
        scatter: f32,
        detail: f32,
        detail_size: f32,
    },
    Eye {
        cornea_roughness: f32,
    },
    Hair {
        strand: [f32; 2],
    },
}

impl Finish {
    pub const SKIN: Finish = Finish::Skin {
        scatter: SCATTER_RADIUS,
        detail: 0.5,
        detail_size: PORE_TILE,
    };
    pub const EYE: Finish = Finish::Eye {
        cornea_roughness: 0.06,
    };
    pub const HAIR: Finish = Finish::Hair { strand: [0.0, 1.0] };

    pub fn of_name(name: &str) -> Finish {
        let name = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
        if has(&["lash", "brow", "hair", "beard", "ponytail", "mustache"]) {
            Finish::HAIR
        } else if has(&[
            "glass", "outfit", "cloth", "suit", "shoe", "shirt", "teeth", "tooth", "tongue",
            "mouth", "eyeao", "eye_ao", "shadow", "eyeline",
        ]) {
            Finish::Plain
        } else if has(&["eye", "iris", "cornea"]) {
            Finish::EYE
        } else if has(&["skin", "head", "face", "body"]) {
            Finish::SKIN
        } else {
            Finish::Plain
        }
    }

    pub(super) fn is_skin(&self) -> bool {
        matches!(self, Finish::Skin { .. })
    }

    pub(super) fn is_hair(&self) -> bool {
        matches!(self, Finish::Hair { .. })
    }

    pub(super) fn packed(&self) -> [f32; 4] {
        match *self {
            Finish::Plain => [0.0; 4],
            Finish::Skin {
                scatter,
                detail,
                detail_size,
            } => [1.0, scatter.max(0.0), detail.max(0.0), detail_size],
            Finish::Eye { cornea_roughness } => [2.0, cornea_roughness.clamp(0.02, 1.0), 0.0, 0.0],
            Finish::Hair { strand: [u, v] } => [3.0, u, v, 0.0],
        }
    }
}

fn hashed(x: usize, y: usize, salt: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ salt.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFFFF) as f32 / 65535.0
}

pub(super) fn strand_flow(image: &Image) -> Image {
    let (w, h) = (image.width, image.height);
    if w == 0 || h == 0 || image.rgba.len() < w * h * 4 {
        return Image {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
    }
    let level = |x: usize, y: usize| {
        let texel = &image.rgba[(y * w + x) * 4..][..4];
        let light = texel[..3].iter().map(|v| *v as f32).sum::<f32>() / 765.0;
        light * texel[3] as f32 / 255.0
    };
    let (cols, rows) = (w.div_ceil(FLOW_BLOCK), h.div_ceil(FLOW_BLOCK));
    let mut tensors = vec![[0.0f32; 3]; cols * rows];
    for y in 1..h.max(2) - 1 {
        for x in 1..w.max(2) - 1 {
            let dx = level(x + 1, y) - level(x - 1, y);
            let dy = level(x, y + 1) - level(x, y - 1);
            let block = &mut tensors[y / FLOW_BLOCK * cols + x / FLOW_BLOCK];
            for (sum, v) in block.iter_mut().zip([dx * dx, dy * dy, dx * dy]) {
                *sum += v;
            }
        }
    }
    for _ in 0..FLOW_SMOOTHING {
        tensors = (0..tensors.len())
            .map(|i| {
                let (x, y) = (i % cols, i / cols);
                let mut sum = [0.0; 3];
                for ny in y.saturating_sub(1)..=(y + 1).min(rows - 1) {
                    for nx in x.saturating_sub(1)..=(x + 1).min(cols - 1) {
                        let near = tensors[ny * cols + nx];
                        sum = std::array::from_fn(|k| sum[k] + near[k] / 9.0);
                    }
                }
                sum
            })
            .collect();
    }
    let byte = |v: f32| ((v * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
    let rgba = tensors
        .iter()
        .flat_map(|[xx, yy, xy]| {
            let (across, turn) = (yy - xx, -2.0 * xy);
            let strength = across.hypot(turn);
            let sure = strength / (xx + yy).max(1.0e-6);
            let unit = 1.0 / strength.max(1.0e-9);
            let seen = ((sure - 0.1) / 0.3).clamp(0.0, 1.0);
            [
                byte(across * unit),
                byte(turn * unit),
                0,
                (seen * 255.0) as u8,
            ]
        })
        .collect();
    Image {
        width: cols,
        height: rows,
        rgba,
    }
}

pub(super) fn pores() -> Image {
    let height: Vec<u8> = (0..PORE_SIDE * PORE_SIDE)
        .map(|i| {
            let place = |v: usize| (v as f32 + 0.5) / PORE_SIDE as f32 * PORE_CELLS as f32;
            let (x, y) = (place(i % PORE_SIDE), place(i / PORE_SIDE));
            let (mut nearest, mut second) = (f32::MAX, f32::MAX);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (cx, cy) = (x.floor() as i32 + dx, y.floor() as i32 + dy);
                    let wrap = |c: i32| c.rem_euclid(PORE_CELLS as i32) as usize;
                    let (wx, wy) = (wrap(cx), wrap(cy));
                    let away = (cx as f32 + 0.15 + 0.7 * hashed(wx, wy, 1) - x)
                        .hypot(cy as f32 + 0.15 + 0.7 * hashed(wx, wy, 2) - y);
                    if away < nearest {
                        (nearest, second) = (away, nearest);
                    } else {
                        second = second.min(away);
                    }
                }
            }
            let crease = ((second - nearest) / 0.35).clamp(0.0, 1.0);
            let pore = (nearest / 0.28).clamp(0.0, 1.0);
            let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
            ((0.55 * smooth(crease) + 0.45 * smooth(pore)) * 255.0).round() as u8
        })
        .collect();
    let bumps = Image {
        width: PORE_SIDE,
        height: PORE_SIDE,
        rgba: height.iter().flat_map(|h| [*h, *h, *h, 255]).collect(),
    };
    let mut normals = bumps.normal_from_height(2.0);
    for (pixel, height) in normals.rgba.as_chunks_mut::<4>().0.iter_mut().zip(height) {
        pixel[3] = height;
    }
    normals
}

#[cfg(test)]
mod tests {
    use super::*;

    fn combed(across: bool) -> Image {
        let line = |i: usize| {
            let step = if across { i / 128 } else { i % 128 };
            let level = if step.is_multiple_of(4) { 220 } else { 60 };
            [level, level, level, 255]
        };
        Image {
            width: 128,
            height: 128,
            rgba: (0..128 * 128).flat_map(line).collect(),
        }
    }

    #[test]
    fn strand_flow_follows_the_lines_painted_in_the_hair_texture() {
        for (across, expected) in [(false, 0), (true, 255)] {
            let flow = strand_flow(&combed(across));
            let middle = (flow.width * flow.height / 2 + flow.width / 2) * 4;
            let turned = flow.rgba[middle];
            assert!(turned.abs_diff(expected) < 20, "across {across}: {turned}");
            assert!(flow.rgba[middle + 3] > 200);
        }
        let blank = strand_flow(&Image {
            width: 64,
            height: 64,
            rgba: vec![90; 64 * 64 * 4],
        });
        assert!(blank.rgba.iter().skip(3).step_by(4).all(|v| *v == 0));
    }

    #[test]
    fn material_names_of_common_avatar_makers_pick_the_right_finish() {
        for (name, expected) in [
            ("Wolf3D_Skin", Finish::SKIN),
            ("AvatarHead", Finish::SKIN),
            ("Human.body", Finish::SKIN),
            ("Wolf3D_Eye", Finish::EYE),
            ("AvatarLeftEyeball", Finish::EYE),
            ("AvatarEyelashes", Finish::HAIR),
            ("mindfront_eyebrows_02", Finish::HAIR),
            ("Human.ponytail01", Finish::HAIR),
            ("EyeAO", Finish::Plain),
            ("Wolf3D_Glasses", Finish::Plain),
            ("Wolf3D_Teeth", Finish::Plain),
            ("outfit_top", Finish::Plain),
        ] {
            assert_eq!(Finish::of_name(name), expected, "{name}");
        }
    }

    #[test]
    fn pores_tile_and_average_to_a_flat_normal() {
        let image = pores();
        let texel = |x: usize, y: usize| &image.rgba[(y * PORE_SIDE + x) * 4..][..4];
        let mean = |channel: usize| {
            image.rgba[channel..]
                .iter()
                .step_by(4)
                .map(|v| *v as f32)
                .sum::<f32>()
                / (PORE_SIDE * PORE_SIDE) as f32
        };
        assert!((mean(0) - 127.5).abs() < 1.5 && (mean(1) - 127.5).abs() < 1.5);
        let steps = |x: usize| -> u32 {
            let next = (x + 1) % PORE_SIDE;
            (0..PORE_SIDE)
                .map(|y| texel(x, y)[3].abs_diff(texel(next, y)[3]) as u32)
                .sum()
        };
        let seam = steps(PORE_SIDE - 1);
        let inside = (0..PORE_SIDE - 1).map(steps).max().unwrap();
        assert!(seam <= inside, "seam {seam} inside {inside}");
    }
}
