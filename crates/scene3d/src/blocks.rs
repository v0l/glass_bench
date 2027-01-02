use super::mips::{Level, Shrink};
use wgpu::{Features, TextureFormat};

pub const MOST_TEXTURE_ERROR: f32 = 4.0;
pub const MOST_COVERAGE_CHANGE: f64 = 0.02;

#[derive(Clone, Debug, PartialEq)]
pub struct SceneTexture {
    pub format: TextureFormat,
    pub width: u32,
    pub height: u32,
    pub levels: u32,
    pub bytes: u64,
    pub error: f32,
    pub rejected: Vec<(TextureFormat, String)>,
}

pub(super) fn sampled_in_hardware(device: &wgpu::Device) -> Features {
    match device.adapter_info().device_type {
        wgpu::DeviceType::Cpu => Features::empty(),
        _ => device.features(),
    }
}

pub(super) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    packed: &Packed,
) -> wgpu::TextureView {
    let about = &packed.about;
    let size = wgpu::Extent3d {
        width: about.width,
        height: about.height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: about.levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: about.format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let block = about.format.block_copy_size(None).expect("a colour format");
    let (across, down) = about.format.block_dimensions();
    for (level, data) in packed.levels.iter().enumerate() {
        let held = size
            .mip_level_size(level as u32, wgpu::TextureDimension::D2)
            .physical_size(about.format);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(held.width / across * block),
                rows_per_image: Some(held.height / down),
            },
            held,
        );
    }
    texture.create_view(&Default::default())
}

pub(super) struct Packed {
    pub(super) about: SceneTexture,
    pub(super) levels: Vec<Vec<u8>>,
}

pub(super) fn packed(levels: &[Level], features: Features, shrink: Shrink) -> Packed {
    let (width, height, _) = &levels[0];
    let about = |format, error, bytes: u64, rejected| SceneTexture {
        format,
        width: *width,
        height: *height,
        levels: levels.len() as u32,
        bytes,
        error,
        rejected,
    };
    let size = |levels: &[Vec<u8>]| levels.iter().map(|l| l.len() as u64).sum();
    let (hit, rejected) = compressed::try_pack(levels, features, shrink);
    if let Some((format, error, data)) = hit {
        return Packed {
            about: about(format, error, size(&data), rejected),
            levels: data,
        };
    }
    let levels: Vec<Vec<u8>> = levels.iter().map(|(_, _, data)| data.clone()).collect();
    Packed {
        about: about(TextureFormat::Rgba8Unorm, 0.0, size(&levels), rejected),
        levels,
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod compressed {
    pub(super) type Hit = (
        Option<(TextureFormat, f32, Vec<Vec<u8>>)>,
        Vec<(TextureFormat, String)>,
    );
    use super::{MOST_COVERAGE_CHANGE, MOST_TEXTURE_ERROR, Shrink};
    use crate::mips::Level;
    use crate::mips::filtered_coverage;
    use ctt_astcenc::{Context, Flags, Preset, Profile, Swizzle};
    use wgpu::{AstcBlock, AstcChannel, Features, TextureFormat};

    const SIDE: u32 = 4;
    const BC7: TextureFormat = TextureFormat::Bc7RgbaUnorm;
    const ASTC: TextureFormat = TextureFormat::Astc {
        block: AstcBlock::B4x4,
        channel: AstcChannel::Unorm,
    };
    const ETC2: TextureFormat = TextureFormat::Etc2Rgb8Unorm;
    const ETC2_ALPHA: TextureFormat = TextureFormat::Etc2Rgba8Unorm;
    const BLOCK_ROWS_A_WORKER: usize = 16;

    pub(super) fn try_pack(levels: &[Level], features: Features, shrink: Shrink) -> Hit {
        let (_, _, base) = &levels[0];
        let etc2 = if base.as_chunks::<4>().0.iter().all(|p| p[3] == 255) {
            ETC2
        } else {
            ETC2_ALPHA
        };
        let mut rejected = Vec::new();
        for format in [BC7, ASTC, etc2] {
            if let Some(reason) = refusal(format, features, [levels[0].0, levels[0].1]) {
                rejected.push((format, reason));
                continue;
            }
            let blocks = match compressed(levels, format, shrink) {
                Ok(blocks) => blocks,
                Err(reason) => {
                    rejected.push((format, reason));
                    continue;
                }
            };
            if let Some(reason) = blocks.too_far(levels, shrink) {
                rejected.push((format, reason));
                continue;
            }
            return (Some((format, blocks.off.rms(), blocks.levels)), rejected);
        }
        (None, rejected)
    }

    #[derive(Clone, Copy, Default)]
    struct Off {
        squared: f64,
        weight: f64,
    }

    struct Blocks {
        levels: Vec<Vec<u8>>,
        alphas: Vec<Vec<f32>>,
        off: Off,
    }

    impl Blocks {
        fn empty(levels: usize) -> Blocks {
            Blocks {
                levels: vec![Vec::new(); levels],
                alphas: vec![Vec::new(); levels],
                off: Off::default(),
            }
        }

        fn append(&mut self, next: Blocks) {
            self.off = self.off.joined(next.off);
            for (level, part) in self.levels.iter_mut().zip(next.levels) {
                level.extend(part);
            }
            for (level, part) in self.alphas.iter_mut().zip(next.alphas) {
                level.extend(part);
            }
        }

        fn too_far(&self, levels: &[Level], shrink: Shrink) -> Option<String> {
            let error = self.off.rms();
            if error > MOST_TEXTURE_ERROR {
                return Some(format!(
                    "off by {error:.2} of 255 rms, more than {MOST_TEXTURE_ERROR}"
                ));
            }
            let Shrink::ByAlpha {
                passes_from: Some(from),
            } = shrink
            else {
                return None;
            };
            levels.iter().zip(&self.alphas).find_map(|(level, seen)| {
                let (w, h) = (level.0 as usize, level.1 as usize);
                let was: Vec<f32> = level
                    .2
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| p[3] as f32)
                    .collect();
                let covers = |alpha: &[f32]| filtered_coverage(alpha, w, h, 1.0, from);
                let change = (covers(&was) - covers(seen)).abs();
                let allowed = MOST_COVERAGE_CHANGE.max(1.0 / (w * h) as f64);
                (change > allowed)
                    .then(|| format!("cut out coverage moves by {change:.3} at {w}x{h}"))
            })
        }
    }

    impl Off {
        fn add(&mut self, was: [u8; 4], is: [u8; 4], by_alpha: bool) {
            let weight = if by_alpha { was[3] as f64 / 255.0 } else { 1.0 };
            let squares =
                std::array::from_fn::<f64, 4, _>(|k| (was[k] as f64 - is[k] as f64).powi(2));
            self.squared += (squares[0] + squares[1] + squares[2]) * weight + squares[3];
            self.weight += 3.0 * weight + 1.0;
        }

        fn joined(self, other: Off) -> Off {
            Off {
                squared: self.squared + other.squared,
                weight: self.weight + other.weight,
            }
        }

        fn rms(self) -> f32 {
            (self.squared / self.weight.max(1.0)).sqrt() as f32
        }
    }

    fn refusal(format: TextureFormat, features: Features, [w, h]: [u32; 2]) -> Option<String> {
        let missing = format.required_features() - features;
        if !missing.is_empty() {
            let names: Vec<_> = missing.iter_names().map(|(name, _)| name).collect();
            return Some(format!(
                "{} is off or missing on this device",
                names.join(", ")
            ));
        }
        let (across, down) = format.block_dimensions();
        (!w.is_multiple_of(across) || !h.is_multiple_of(down))
            .then(|| format!("{w}x{h} is not a whole number of {across}x{down} blocks"))
    }

    fn compressed(
        levels: &[Level],
        format: TextureFormat,
        shrink: Shrink,
    ) -> Result<Blocks, String> {
        let by_alpha = shrink != Shrink::Plain;
        let rows = levels[0].1.div_ceil(SIDE) as usize;
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let workers = rows.div_ceil(BLOCK_ROWS_A_WORKER).min(cores);
        let share = |worker: usize| {
            let mut coder = Coder::new(format)?;
            let mut part = Blocks::empty(levels.len());
            for (i, level) in levels.iter().enumerate() {
                let rows = level.1.div_ceil(SIDE) as usize;
                let mine = rows * worker / workers..rows * (worker + 1) / workers;
                if mine.is_empty() {
                    continue;
                }
                let first_row = mine.start * SIDE as usize;
                let strip = Strip::cut(level, mine);
                let blocks = coder.encode(&strip)?;
                let seen = decoded(format, &blocks, &strip)?;
                let (w, h) = (level.0 as usize, level.1 as usize);
                let was = strip.rgba.as_chunks::<4>().0;
                let across = strip.width as usize;
                let shown = (strip.height as usize).min(h - first_row);
                for (was, is) in was.chunks(across).zip(seen.chunks(across)).take(shown) {
                    for (was, is) in was.iter().zip(is).take(w) {
                        let [b, g, r, a] = is.to_le_bytes();
                        part.off.add(*was, [r, g, b, a], by_alpha);
                        if by_alpha {
                            part.alphas[i].push(a as f32);
                        }
                    }
                }
                part.levels[i] = blocks;
            }
            Ok::<_, String>(part)
        };
        let shares: Vec<_> = std::thread::scope(|scope| {
            let share = &share;
            let others: Vec<_> = (1..workers)
                .map(|w| scope.spawn(move || share(w)))
                .collect();
            let first = share(0);
            let others = others.into_iter().map(|o| {
                o.join()
                    .unwrap_or_else(|_| Err("the encoder failed".into()))
            });
            std::iter::once(first).chain(others).collect()
        });
        let mut whole = Blocks::empty(levels.len());
        for share in shares {
            whole.append(share?);
        }
        Ok(whole)
    }

    struct Strip {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    }

    impl Strip {
        fn cut((w, h, data): &Level, block_rows: std::ops::Range<usize>) -> Strip {
            let (w, h) = (*w as usize, *h as usize);
            let side = SIDE as usize;
            let width = w.next_multiple_of(side);
            let mut rgba = Vec::with_capacity(width * block_rows.len() * side * 4);
            for y in block_rows.start * side..block_rows.end * side {
                let row = &data[y.min(h - 1) * w * 4..][..w * 4];
                rgba.extend_from_slice(row);
                for _ in w..width {
                    rgba.extend_from_slice(&row[(w - 1) * 4..]);
                }
            }
            Strip {
                width: width as u32,
                height: (block_rows.len() * side) as u32,
                rgba,
            }
        }

        fn block_by_block(&self) -> Vec<u8> {
            let (side, pitch) = (SIDE as usize, self.width as usize * 4);
            let mut out = Vec::with_capacity(self.rgba.len());
            for rows in self.rgba.chunks_exact(pitch * side) {
                for x in (0..pitch).step_by(side * 4) {
                    for row in rows.chunks_exact(pitch) {
                        out.extend_from_slice(&row[x..x + side * 4]);
                    }
                }
            }
            out
        }

        fn bgra(&self) -> Vec<u8> {
            let mut out = self.rgba.clone();
            out.as_chunks_mut::<4>()
                .0
                .iter_mut()
                .for_each(|p| p.swap(0, 2));
            out
        }
    }

    enum Coder {
        Bc7,
        Astc { quick: Context, careful: Context },
        Etc2,
        Etc2Alpha,
    }

    fn astc_context(preset: Preset) -> Result<Context, String> {
        ctt_astcenc::config_init(Profile::Ldr, SIDE, SIDE, 1, preset, Flags::empty())
            .and_then(|config| Context::new(&config))
            .map_err(|e| e.to_string())
    }

    impl Coder {
        fn new(format: TextureFormat) -> Result<Coder, String> {
            match format {
                BC7 => Ok(Coder::Bc7),
                ASTC => Ok(Coder::Astc {
                    quick: astc_context(Preset::Fast)?,
                    careful: astc_context(Preset::Medium)?,
                }),
                ETC2 => Ok(Coder::Etc2),
                ETC2_ALPHA => Ok(Coder::Etc2Alpha),
                other => Err(format!("no encoder for {other:?}")),
            }
        }

        fn encode(&mut self, strip: &Strip) -> Result<Vec<u8>, String> {
            let (w, h) = (strip.width, strip.height);
            match self {
                Coder::Bc7 => Ok(ctt_bc7f::compress_blocks(
                    &strip.block_by_block(),
                    ctt_bc7f::bindings::cPackBC7FlagDefaultFast,
                )),
                Coder::Astc { quick, careful } => {
                    let few = strip.width.max(strip.height) <= SIDE * BLOCK_ROWS_A_WORKER as u32;
                    let context = if few { careful } else { quick };
                    let mut texels = strip.rgba.clone();
                    let mut slices = [texels.as_mut_ptr().cast()];
                    let mut image = ctt_astcenc::bindings::astcenc_image {
                        dim_x: w,
                        dim_y: h,
                        dim_z: 1,
                        data_type: ctt_astcenc::bindings::astcenc_type_ASTCENC_TYPE_U8,
                        data: slices.as_mut_ptr(),
                    };
                    let mut out = vec![0; (w * h) as usize];
                    context
                        .compress(&mut image, Swizzle::IDENTITY, &mut out)
                        .and_then(|_| context.compress_reset())
                        .map_err(|e| e.to_string())?;
                    Ok(out)
                }
                Coder::Etc2 => {
                    let texels = strip.bgra();
                    let surface = ctt_etcpak::Surface::new(&texels, w, h);
                    Ok(ctt_etcpak::etc2_rgb::compress_blocks(&surface, true))
                }
                Coder::Etc2Alpha => {
                    let texels = strip.bgra();
                    let surface = ctt_etcpak::Surface::new(&texels, w, h);
                    Ok(ctt_etcpak::etc2_rgba::compress_blocks(&surface, true))
                }
            }
        }
    }

    fn decoded(format: TextureFormat, blocks: &[u8], strip: &Strip) -> Result<Vec<u32>, String> {
        let (w, h) = (strip.width as usize, strip.height as usize);
        let mut out = vec![0u32; w * h];
        match format {
            BC7 => texture2ddecoder::decode_bc7(blocks, w, h, &mut out),
            ASTC => texture2ddecoder::decode_astc(blocks, w, h, 4, 4, &mut out),
            ETC2 => texture2ddecoder::decode_etc2_rgb(blocks, w, h, &mut out),
            ETC2_ALPHA => texture2ddecoder::decode_etc2_rgba8(blocks, w, h, &mut out),
            _ => Err("no decoder for this format"),
        }?;
        Ok(out)
    }
}

#[cfg(target_arch = "wasm32")]
mod compressed {
    pub(super) type Hit = (
        Option<(wgpu::TextureFormat, f32, Vec<Vec<u8>>)>,
        Vec<(wgpu::TextureFormat, String)>,
    );
    use super::Shrink;
    use crate::mips::Level;
    use wgpu::Features;

    pub(super) fn try_pack(_levels: &[Level], _features: Features, _shrink: Shrink) -> Hit {
        (None, Vec::new())
    }
}
