use super::{AlphaMode, Image, Pbr, to_linear, to_srgb};

const MOST_LEVELS: usize = 12;
const SUBSAMPLES: usize = 4;
const SEARCH_STEPS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Shrink {
    Plain,
    ByAlpha { passes_from: Option<u8> },
}

impl Shrink {
    pub(super) fn colour(pbr: Pbr, strand_cutoff: Option<f32>) -> Shrink {
        let cutoff = match pbr.alpha {
            AlphaMode::Opaque => return Shrink::Plain,
            AlphaMode::Mask { cutoff } => Some(cutoff),
            AlphaMode::Blend => strand_cutoff,
        };
        let passes_from = cutoff
            .map(|c| (c / pbr.base_alpha * 255.0).ceil())
            .filter(|t| (1.0..=255.0).contains(t))
            .map(|t| t as u8);
        Shrink::ByAlpha { passes_from }
    }
}

type Level = (u32, u32, Vec<u8>);

pub(super) fn treatment(slot: usize, explicit: bool, colour: Shrink) -> Shrink {
    if slot == 0 && !explicit {
        colour
    } else {
        Shrink::Plain
    }
}

pub(super) fn mip_levels(image: &Image, shrink: Shrink) -> Vec<Level> {
    let size = image.width * image.height * 4;
    let first = (
        image.width as u32,
        image.height as u32,
        image.rgba[..size].to_vec(),
    );
    match shrink {
        Shrink::ByAlpha { passes_from } if first.2.chunks(4).any(|p| p[3] > 0) => {
            by_alpha(first, passes_from)
        }
        _ => plain(first),
    }
}

fn plain(first: Level) -> Vec<Level> {
    let mut levels = vec![first];
    while levels.len() < MOST_LEVELS {
        let (w, h, data) = levels.last().expect("first level");
        if *w == 1 && *h == 1 {
            break;
        }
        let next = halved(*w, *h, data);
        levels.push(next);
    }
    levels
}

fn halved(w: u32, h: u32, data: &[u8]) -> Level {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut next = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                let sx = (x * 2 + dx).min(w - 1);
                let sy = (y * 2 + dy).min(h - 1);
                let at = ((sy * w + sx) * 4) as usize;
                [data[at], data[at + 1], data[at + 2], data[at + 3]]
            });
            next.extend(mean(four));
        }
    }
    (nw, nh, next)
}

fn mean(four: [[u8; 4]; 4]) -> [u8; 4] {
    std::array::from_fn(|k| ((four.iter().map(|p| p[k] as u32).sum::<u32>() + 2) / 4) as u8)
}

struct Weighed {
    w: u32,
    h: u32,
    texels: Vec<[f32; 4]>,
}

fn weighed((w, h, data): &Level) -> Weighed {
    let linear: [f32; 256] = std::array::from_fn(|v| to_linear(v as f32 / 255.0));
    let texels = data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let a = p[3] as f32;
            let [r, g, b] = [p[0], p[1], p[2]].map(|v| linear[v as usize] * a);
            [r, g, b, a]
        })
        .collect();
    Weighed {
        w: *w,
        h: *h,
        texels,
    }
}

fn halved_weighed(from: &Weighed) -> Weighed {
    let (w, h) = ((from.w / 2).max(1), (from.h / 2).max(1));
    let mut texels = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| {
                let sx = (x * 2 + dx).min(from.w - 1);
                let sy = (y * 2 + dy).min(from.h - 1);
                from.texels[(sy * from.w + sx) as usize]
            });
            texels.push(std::array::from_fn(|k| {
                four.iter().map(|p| p[k]).sum::<f32>() / 4.0
            }));
        }
    }
    Weighed { w, h, texels }
}

fn encoded(linear: [f32; 3]) -> [u8; 3] {
    linear.map(|v| (to_srgb(v) * 255.0).round().clamp(0.0, 255.0) as u8)
}

fn by_alpha(first: Level, passes_from: Option<u8>) -> Vec<Level> {
    let mut chain = vec![weighed(&first)];
    while chain.len() < MOST_LEVELS {
        let last = chain.last().expect("first level");
        if last.w == 1 && last.h == 1 {
            break;
        }
        let next = halved_weighed(last);
        chain.push(next);
    }
    let share = passes_from.map(|from| {
        let (w, h) = (first.0 as usize, first.1 as usize);
        let full = filtered_coverage(&alphas_of(&first.2), w, h, 1.0, from);
        (from, full)
    });
    let mut colours: Vec<Vec<[f32; 3]>> = vec![Vec::new(); chain.len()];
    for i in (0..chain.len()).rev() {
        let level = &chain[i];
        let below = chain.get(i + 1);
        colours[i] = level
            .texels
            .iter()
            .enumerate()
            .map(|(at, t)| match below {
                _ if t[3] > 0.0 => [t[0] / t[3], t[1] / t[3], t[2] / t[3]],
                Some(below) => {
                    let at = at as u32;
                    let x = (at % level.w / 2).min(below.w - 1);
                    let y = (at / level.w / 2).min(below.h - 1);
                    colours[i + 1][(y * below.w + x) as usize]
                }
                None => [0.0; 3],
            })
            .collect();
    }
    let mut full = first;
    for (at, p) in full.2.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if p[3] == 0 {
            p[..3].copy_from_slice(&encoded(colours[0][at]));
        }
    }
    let mut levels = vec![full];
    for (level, colour) in chain.iter().zip(&colours).skip(1) {
        let mean: Vec<f32> = level.texels.iter().map(|t| t[3]).collect();
        let scale = share.map_or(1.0, |(from, wanted)| {
            let (w, h) = (level.w as usize, level.h as usize);
            coverage_scale(&mean, w, h, from, wanted)
        });
        let alpha = mean.iter().map(|a| (a * scale).round().min(255.0) as u8);
        let data = colour
            .iter()
            .zip(alpha)
            .flat_map(|(c, a)| {
                let [r, g, b] = encoded(*c);
                [r, g, b, a]
            })
            .collect();
        levels.push((level.w, level.h, data));
    }
    levels
}

fn alphas_of(data: &[u8]) -> Vec<f32> {
    data.chunks(4).map(|p| p[3] as f32).collect()
}

fn filtered_coverage(alpha: &[f32], w: usize, h: usize, scale: f32, from: u8) -> f64 {
    let edge = from as f32 - 0.5;
    let at = |x: usize, y: usize| (alpha[(y % h) * w + x % w] * scale).min(255.0);
    let steps: [f32; SUBSAMPLES] = std::array::from_fn(|i| (i as f32 + 0.5) / SUBSAMPLES as f32);
    let mut over = 0usize;
    for y in 0..h {
        for x in 0..w {
            let [a, b, c, d] = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            if a.min(b).min(c).min(d) >= edge {
                over += SUBSAMPLES * SUBSAMPLES;
            } else if a.max(b).max(c).max(d) >= edge {
                for v in steps {
                    let (left, right) = (a + (c - a) * v, b + (d - b) * v);
                    over += steps
                        .iter()
                        .filter(|u| left + (right - left) * **u >= edge)
                        .count();
                }
            }
        }
    }
    over as f64 / (w * h * SUBSAMPLES * SUBSAMPLES) as f64
}

fn coverage_scale(alpha: &[f32], w: usize, h: usize, from: u8, wanted: f64) -> f32 {
    let (mut low, mut high) = (0.0f32, 255.0f32);
    for _ in 0..SEARCH_STEPS {
        let mid = (low + high) * 0.5;
        if filtered_coverage(alpha, w, h, mid, from) < wanted {
            low = mid;
        } else {
            high = mid;
        }
    }
    let off = |scale| (filtered_coverage(alpha, w, h, scale, from) - wanted).abs();
    if off(low) < off(high) { low } else { high }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu_tests::hairs;

    const BROW: [u8; 3] = [90, 60, 40];

    fn brow(size: usize) -> Image {
        hairs(size, BROW, 255)
    }

    fn coverage(level: &Level, from: u8) -> f64 {
        let (w, h) = (level.0 as usize, level.1 as usize);
        filtered_coverage(&alphas_of(&level.2), w, h, 1.0, from)
    }

    fn pbr(alpha: AlphaMode) -> Pbr {
        Pbr {
            alpha,
            ..Pbr::default()
        }
    }

    #[test]
    fn every_mip_of_a_brow_keeps_its_coverage_and_colour() {
        for cutoff in [0.2, 0.35, 0.5, 0.75] {
            let shrink = Shrink::colour(pbr(AlphaMode::Mask { cutoff }), None);
            let Shrink::ByAlpha {
                passes_from: Some(from),
            } = shrink
            else {
                panic!("{shrink:?}");
            };
            let levels = mip_levels(&brow(512), shrink);
            let full = coverage(&levels[0], from);
            for level in levels.iter().filter(|l| l.0 >= 16) {
                let off = (coverage(level, from) - full).abs();
                assert!(
                    off <= 0.03,
                    "cutoff {cutoff}, {} wide: {} against {full}",
                    level.0,
                    coverage(level, from)
                );
                for p in level.2.chunks(4).filter(|p| p[3] > 0) {
                    assert!(
                        (0..3).all(|k| p[k].abs_diff(BROW[k]) <= 2),
                        "cutoff {cutoff}, {} wide: {p:?}",
                        level.0
                    );
                }
            }
        }
    }

    #[test]
    fn clear_texels_take_the_colour_beside_them_so_filtering_does_not_darken() {
        let shrink = Shrink::colour(pbr(AlphaMode::Blend), None);
        for level in mip_levels(&brow(64), shrink) {
            assert!(
                level
                    .2
                    .chunks(4)
                    .all(|p| (0..3).all(|k| p[k].abs_diff(BROW[k]) <= 2)),
                "{} wide",
                level.0
            );
        }
    }

    #[test]
    fn only_an_implicit_colour_map_is_shrunk_by_alpha() {
        let colour = Shrink::ByAlpha {
            passes_from: Some(128),
        };
        for slot in 0..5 {
            let wanted = if slot == 0 { colour } else { Shrink::Plain };
            assert_eq!(treatment(slot, false, colour), wanted);
            assert_eq!(treatment(slot, true, colour), Shrink::Plain);
        }
    }

    #[test]
    fn an_image_clear_all_over_keeps_its_colour() {
        let image = Image {
            width: 2,
            height: 1,
            rgba: vec![220, 60, 30, 0, 220, 60, 30, 0],
        };
        for level in mip_levels(&image, Shrink::ByAlpha { passes_from: None }) {
            assert!(level.2.chunks(4).all(|p| p == [220, 60, 30, 0]));
        }
    }

    #[test]
    fn colour_is_averaged_in_linear_light() {
        let image = Image {
            width: 2,
            height: 1,
            rgba: vec![0, 0, 0, 255, 255, 255, 255, 255],
        };
        let levels = mip_levels(&image, Shrink::ByAlpha { passes_from: None });
        assert_eq!(levels[1].2, [188, 188, 188, 255]);
        assert_eq!(mip_levels(&image, Shrink::Plain)[1].2, [128, 128, 128, 255]);
    }

    #[test]
    fn blended_alpha_is_the_plain_mean() {
        let by_alpha = mip_levels(&brow(64), Shrink::colour(pbr(AlphaMode::Blend), None));
        let plain = mip_levels(&brow(64), Shrink::Plain);
        for (a, b) in by_alpha.iter().zip(&plain) {
            assert!(
                a.2.chunks(4)
                    .zip(b.2.chunks(4))
                    .all(|(a, b)| a[3].abs_diff(b[3]) <= 2)
            );
        }
    }

    #[test]
    fn the_cutoff_that_shrinking_keeps_is_the_one_the_shader_tests() {
        let from = |alpha, base_alpha, strands| match Shrink::colour(
            Pbr {
                base_alpha,
                ..pbr(alpha)
            },
            strands,
        ) {
            Shrink::Plain => None,
            Shrink::ByAlpha { passes_from } => Some(passes_from),
        };
        assert_eq!(from(AlphaMode::Opaque, 1.0, Some(0.5)), None);
        assert_eq!(from(AlphaMode::Blend, 1.0, None), Some(None));
        assert_eq!(from(AlphaMode::Blend, 1.0, Some(0.5)), Some(Some(128)));
        assert_eq!(
            from(AlphaMode::Mask { cutoff: 0.35 }, 1.0, None),
            Some(Some(90))
        );
        assert_eq!(
            from(AlphaMode::Mask { cutoff: 0.35 }, 0.5, None),
            Some(Some(179))
        );
        assert_eq!(
            from(AlphaMode::Mask { cutoff: 0.5 }, 0.25, None),
            Some(None)
        );
        assert_eq!(from(AlphaMode::Mask { cutoff: 0.0 }, 1.0, None), Some(None));
    }
}
