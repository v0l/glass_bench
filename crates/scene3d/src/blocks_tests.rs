use super::blocks::{MOST_COVERAGE_CHANGE, MOST_TEXTURE_ERROR, Packed, packed};
use super::gpu_tests::hairs;
use super::mips::{Shrink, mip_levels};
use super::*;
use wgpu::{Features, TextureFormat};

const BLOCK_FEATURES: [Features; 3] = [
    Features::TEXTURE_COMPRESSION_BC,
    Features::TEXTURE_COMPRESSION_ASTC,
    Features::TEXTURE_COMPRESSION_ETC2,
];

fn masks() -> impl Iterator<Item = Features> {
    (0..1 << BLOCK_FEATURES.len()).map(|mask| {
        let on = |i: &usize| mask >> i & 1 == 1;
        (0..BLOCK_FEATURES.len())
            .filter(on)
            .map(|i| BLOCK_FEATURES[i])
            .fold(Features::empty(), |all, one| all | one)
    })
}

fn waves(w: usize, h: usize, alpha: impl Fn(f32, f32) -> u8) -> Image {
    let rgba = (0..w * h)
        .flat_map(|i| {
            let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
            let wave = |rate: f32, turn: f32| {
                (127.5
                    + 24.0 * ((x * rate + y * (rate - 3.0)) * std::f32::consts::TAU + turn).sin())
                    as u8
            };
            [wave(2.0, 0.0), wave(3.0, 1.0), wave(1.0, 2.0), alpha(x, y)]
        })
        .collect();
    Image {
        width: w,
        height: h,
        rgba,
    }
}

fn noise(side: usize) -> Image {
    let mut seed = 0x9E37_79B9u32;
    let rgba = (0..side * side)
        .flat_map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let [r, g, b, _] = seed.to_le_bytes();
            [r, g, b, 255]
        })
        .collect();
    Image {
        width: side,
        height: side,
        rgba,
    }
}

fn pack(image: &Image, features: Features, shrink: Shrink) -> Packed {
    packed(&mip_levels(image, shrink), features, shrink)
}

#[test]
fn every_feature_combination_has_a_route() {
    let solid = waves(64, 64, |_, _| 255);
    let clear = waves(64, 64, |x, _| (x * 255.0) as u8);
    for features in masks() {
        for (image, etc2) in [
            (&solid, TextureFormat::Etc2Rgb8Unorm),
            (&clear, TextureFormat::Etc2Rgba8Unorm),
        ] {
            let about = pack(image, features, Shrink::Plain).about;
            let offered = |f| features.contains(f);
            let name = format!("{:?}", about.format);
            if offered(Features::TEXTURE_COMPRESSION_BC) {
                assert_eq!(about.format, TextureFormat::Bc7RgbaUnorm);
            } else if offered(Features::TEXTURE_COMPRESSION_ASTC) {
                assert!(name.starts_with("Astc"), "{features:?}: {name}");
            } else if offered(Features::TEXTURE_COMPRESSION_ETC2) {
                assert_eq!(about.format, etc2, "{:?}", about.rejected);
            } else {
                assert_eq!(about.format, TextureFormat::Rgba8Unorm);
                assert_eq!(about.rejected.len(), BLOCK_FEATURES.len());
            }
            assert!(features.contains(about.format.required_features()));
            assert!(about.error <= MOST_TEXTURE_ERROR);
        }
    }
}

#[test]
fn blocks_take_a_quarter_of_the_memory_or_less() {
    let image = waves(256, 128, |_, _| 255);
    let plain = pack(&image, Features::empty(), Shrink::Plain).about.bytes;
    for feature in BLOCK_FEATURES {
        let about = pack(&image, feature, Shrink::Plain).about;
        let share = plain as f64 / about.bytes as f64;
        assert!(share > 3.95, "{:?} saves only {share:.2}", about.format);
    }
}

#[test]
fn a_picture_that_is_not_whole_blocks_stays_plain_and_says_why() {
    for (w, h) in [(1, 1), (2, 2), (30, 32), (32, 31), (5, 3)] {
        let about = pack(&waves(w, h, |_, _| 255), Features::all(), Shrink::Plain).about;
        assert_eq!(about.format, TextureFormat::Rgba8Unorm, "{w}x{h}");
        assert_eq!(about.rejected.len(), BLOCK_FEATURES.len());
        assert!(
            about
                .rejected
                .iter()
                .all(|(_, why)| why.contains("whole number"))
        );
    }
}

#[test]
fn long_thin_pictures_and_odd_mips_pack_every_level() {
    for (w, h) in [(4, 256), (256, 4), (12, 20), (100, 36)] {
        for feature in BLOCK_FEATURES {
            let image = waves(w, h, |_, _| 255);
            let levels = mip_levels(&image, Shrink::Plain);
            let done = pack(&image, feature, Shrink::Plain);
            let block = done.about.format.block_copy_size(None).unwrap();
            let (across, down) = done.about.format.block_dimensions();
            for (level, data) in levels.iter().zip(&done.levels) {
                let wanted = level.0.div_ceil(across) * level.1.div_ceil(down) * block;
                assert_eq!(data.len() as u32, wanted, "{w}x{h} {:?}", done.about.format);
            }
        }
    }
}

#[test]
fn a_picture_blocks_cannot_hold_stays_plain() {
    let about = pack(&noise(64), Features::all(), Shrink::Plain).about;
    assert_eq!(about.format, TextureFormat::Rgba8Unorm);
    assert!(about.rejected.iter().all(|(_, why)| why.contains("rms")));
}

#[test]
fn the_alpha_channel_survives_every_format() {
    let image = waves(64, 64, |x, y| {
        if (x - 0.5).hypot(y - 0.5) < 0.4 {
            255
        } else {
            0
        }
    });
    for feature in BLOCK_FEATURES {
        let shrink = Shrink::ByAlpha {
            passes_from: Some(128),
        };
        let about = pack(&image, feature, shrink).about;
        assert_ne!(about.format, TextureFormat::Etc2Rgb8Unorm);
        assert_ne!(
            about.format,
            TextureFormat::Rgba8Unorm,
            "{:?}",
            about.rejected
        );
    }
}

#[test]
fn cut_out_hair_keeps_its_coverage_or_stays_plain() {
    let shrink = Shrink::ByAlpha {
        passes_from: Some(90),
    };
    for feature in BLOCK_FEATURES {
        let about = pack(&hairs(256, [60, 40, 30], 255), feature, shrink).about;
        println!(
            "{feature:?}: {:?} off {:.2} {:?}",
            about.format, about.error, about.rejected
        );
        assert!(about.error <= MOST_TEXTURE_ERROR);
        for (_, why) in about
            .rejected
            .iter()
            .filter(|(f, _)| feature.contains(f.required_features()))
        {
            assert!(why.contains("coverage") || why.contains("rms"), "{why}");
        }
    }
    assert!(MOST_COVERAGE_CHANGE < 0.05);
}

const STILL: u32 = 160;
const MOST_STILL_ERROR: f64 = 1.5;

fn textured(alpha: AlphaMode, explicit: bool) -> Viewer<ModelMaterial> {
    let image = match alpha {
        AlphaMode::Opaque => waves(128, 128, |_, _| 255),
        _ => hairs(128, [60, 40, 30], 255),
    };
    let mut scene = Scene {
        radius: 1.5,
        ..Default::default()
    };
    if explicit {
        let levels = mip_levels(&image, Shrink::Plain)
            .into_iter()
            .map(|(w, h, rgba)| Image {
                width: w as usize,
                height: h as usize,
                rgba,
            })
            .collect();
        let levels = ExplicitImage::new(levels, ImageEncoding::Srgb).unwrap();
        scene.explicit_images.insert(0, levels);
    }
    scene.images.push(image);
    scene.surfaces.push(Surface {
        positions: vec![
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ],
        normals: vec![[0.0, 0.0, 1.0]; 6],
        uvs: vec![
            [0.0, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0],
        ],
        texture: Some(0),
        material: ModelMaterial {
            pbr: Pbr {
                alpha,
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    });
    let above = Camera {
        yaw: 0.0,
        pitch: std::f32::consts::FRAC_PI_2,
        ..Default::default()
    };
    Viewer::new(std::sync::Arc::new(scene), above)
}

#[test]
fn stills_of_every_format_the_adapter_has_stay_near_the_plain_ones() {
    let mut renderer = super::gpu_tests::renderer();
    let (device, _) = super::gpu_tests::gpu();
    for (alpha, explicit) in [
        (AlphaMode::Opaque, false),
        (AlphaMode::Opaque, true),
        (AlphaMode::Mask { cutoff: 0.35 }, false),
        (AlphaMode::Blend, false),
    ] {
        let viewer = textured(alpha, explicit);
        renderer.limit_block_textures(Features::empty());
        let plain = renderer.render_rgba(&viewer, STILL, STILL).unwrap();
        assert!(plain.as_chunks::<4>().0.iter().any(|p| p != &plain[..4]));
        for features in masks() {
            renderer.limit_block_textures(features);
            let seen = renderer.render_rgba(&viewer, STILL, STILL).unwrap();
            let used = renderer.textures().next().unwrap().format;
            let offered = device.features() & features;
            assert_eq!(used.is_compressed(), !offered.is_empty(), "{used:?}");
            assert_eq!(used.is_srgb(), explicit);
            let squares = plain.iter().zip(&seen);
            let squares: f64 = squares.map(|(a, b)| (a.abs_diff(*b) as f64).powi(2)).sum();
            let error = (squares / plain.len() as f64).sqrt();
            println!("{alpha:?} {used:?}: {error:.3}");
            assert!(error <= MOST_STILL_ERROR, "{alpha:?} {used:?}: {error}");
        }
    }
}

#[test]
fn a_software_adapter_samples_plain_texels_unless_asked() {
    let (device, _) = super::gpu_tests::gpu();
    let mut renderer = super::gpu_tests::renderer();
    renderer
        .render_rgba(&textured(AlphaMode::Opaque, false), 32, 32)
        .unwrap();
    let used = renderer.textures().next().unwrap().format;
    let software = device.adapter_info().device_type == wgpu::DeviceType::Cpu;
    let blocks = BLOCK_FEATURES
        .iter()
        .any(|f| device.features().contains(*f));
    assert_eq!(used.is_compressed(), blocks && !software);
}
