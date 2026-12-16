#![no_std]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

mod fmath;
mod raster;
mod text;

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use glass_bench_paint::{
    Item, Painter, Quality, TextMeasurer, TextMetrics, TextStyle, TextureId, TextureUpload,
};

pub use raster::Texture;
pub use text::{FontFace, Fonts};

use raster::{Canvas, Enabled, draw_quad};

const SMALL_QUAD_PX: f32 = 12.0;
use text::{GlyphCache, TextDraw, draw_text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgb,
    Bgr,
    Bitmask { red: u32, green: u32, blue: u32 },
}

impl PixelFormat {
    pub fn pack(self, r: u8, g: u8, b: u8) -> u32 {
        match self {
            PixelFormat::Rgb => r as u32 | (g as u32) << 8 | (b as u32) << 16,
            PixelFormat::Bgr => b as u32 | (g as u32) << 8 | (r as u32) << 16,
            PixelFormat::Bitmask { red, green, blue } => fit(r, red) | fit(g, green) | fit(b, blue),
        }
    }

    pub fn unpack(self, v: u32) -> (u8, u8, u8) {
        match self {
            PixelFormat::Rgb => (
                (v & 0xff) as u8,
                ((v >> 8) & 0xff) as u8,
                ((v >> 16) & 0xff) as u8,
            ),
            PixelFormat::Bgr => (
                ((v >> 16) & 0xff) as u8,
                ((v >> 8) & 0xff) as u8,
                (v & 0xff) as u8,
            ),
            PixelFormat::Bitmask { red, green, blue } => {
                (extract(v, red), extract(v, green), extract(v, blue))
            }
        }
    }

    pub fn usable(self) -> bool {
        match self {
            PixelFormat::Bitmask { red, green, blue } => {
                red != 0
                    && green != 0
                    && blue != 0
                    && red & green == 0
                    && red & blue == 0
                    && green & blue == 0
            }
            _ => true,
        }
    }
}

fn extract(v: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let bits = (mask >> shift).count_ones();
    let raw = (v & mask) >> shift;
    if bits >= 8 {
        (raw >> (bits - 8)) as u8
    } else {
        ((raw * 255) / ((1u32 << bits) - 1)) as u8
    }
}

fn fit(v: u8, mask: u32) -> u32 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let bits = (mask >> shift).count_ones();
    let top = if bits >= 8 {
        (v as u32) << (bits - 8)
    } else {
        (v as u32) >> (8 - bits)
    };
    (top << shift) & mask
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SoftStats {
    pub quads: usize,
    pub texts: usize,
    pub skipped: usize,
    pub quad_pixels: usize,
    pub small_quads: usize,
    pub small_quad_pixels: usize,
    pub glyphs: usize,
    pub glyphs_rasterised: usize,
    pub glyph_pixels: usize,
    pub dirty: PixelRect,
    pub blitted_pixels: usize,
}

pub struct Soft {
    w: usize,
    h: usize,
    front: Vec<u8>,
    back: Vec<u8>,
    first: bool,
    quality: Quality,
    fonts: Fonts,
    glyphs: GlyphCache,
    textures: BTreeMap<u32, Texture>,
    pub stats: SoftStats,
}

impl Soft {
    pub fn new(w: usize, h: usize, quality: Quality, fonts: Fonts) -> Soft {
        Soft {
            w,
            h,
            front: vec![0; w * h * 4],
            back: vec![0; w * h * 4],
            first: true,
            quality,
            fonts,
            glyphs: GlyphCache::default(),
            textures: BTreeMap::new(),
            stats: SoftStats::default(),
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    pub fn resize(&mut self, w: usize, h: usize) {
        if w == self.w && h == self.h {
            return;
        }
        self.w = w;
        self.h = h;
        self.front = vec![0; w * h * 4];
        self.back = vec![0; w * h * 4];
        self.first = true;
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    pub fn set_quality(&mut self, q: Quality) {
        self.quality = q;
    }

    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    pub fn set_texture(&mut self, id: TextureId, tex: Texture) {
        self.textures.insert(id.0, tex);
    }

    pub fn remove_texture(&mut self, id: TextureId) {
        self.textures.remove(&id.0);
    }

    pub fn rgba(&self) -> &[u8] {
        &self.back
    }

    pub fn render(&mut self, painter: &Painter) {
        let profile = self.quality.profile();
        let enabled = Enabled {
            shadows: profile.shadow,
            glow: profile.glow,
        };
        self.stats.quads = 0;
        self.stats.texts = 0;
        self.stats.skipped = 0;
        self.stats.quad_pixels = 0;
        self.stats.small_quads = 0;
        self.stats.small_quad_pixels = 0;
        self.stats.glyphs = 0;
        self.stats.glyphs_rasterised = 0;
        self.stats.glyph_pixels = 0;
        for px in self.back.as_chunks_mut::<4>().0 {
            *px = [0, 0, 0, 255];
        }
        let (w, h) = (self.w as i32, self.h as i32);
        let Soft {
            back,
            fonts,
            glyphs,
            textures,
            stats,
            ..
        } = self;
        let mut canvas = Canvas { w, h, px: back };
        for item in &painter.items {
            match item {
                Item::Quad(q, tex) => {
                    if *tex == TextureId::GLASS {
                        stats.skipped += 1;
                        continue;
                    }
                    let t = if *tex == TextureId::WHITE {
                        None
                    } else {
                        textures.get(&tex.0)
                    };
                    stats.quads += 1;
                    let visited = draw_quad(&mut canvas, q, t, enabled);
                    stats.quad_pixels += visited;
                    if q.rect[2] <= SMALL_QUAD_PX && q.rect[3] <= SMALL_QUAD_PX {
                        stats.small_quads += 1;
                        stats.small_quad_pixels += visited;
                    }
                }
                Item::Text(t) => {
                    stats.texts += 1;
                    let counts = draw_text(
                        &mut canvas,
                        fonts,
                        glyphs,
                        &TextDraw {
                            text: &t.text,
                            style: &t.style,
                            x: t.x,
                            y: t.y,
                            scale: t.scale,
                            clip: [t.clip.x, t.clip.y, t.clip.w, t.clip.h],
                        },
                    );
                    stats.glyphs += counts.glyphs;
                    stats.glyphs_rasterised += counts.rasterised;
                    stats.glyph_pixels += counts.pixels;
                }
                Item::Snapshot => {}
            }
        }
    }

    pub fn dirty(&self) -> Option<PixelRect> {
        if self.first {
            return Some(PixelRect {
                x: 0,
                y: 0,
                w: self.w as u32,
                h: self.h as u32,
            });
        }
        let stride = self.w * 4;
        let mut y0 = usize::MAX;
        let mut y1 = 0;
        let mut x0 = usize::MAX;
        let mut x1 = 0;
        for y in 0..self.h {
            let a = &self.back[y * stride..(y + 1) * stride];
            let b = &self.front[y * stride..(y + 1) * stride];
            if a == b {
                continue;
            }
            let first = a.iter().zip(b).position(|(p, q)| p != q).unwrap_or(0) / 4;
            let last = a.iter().zip(b).rposition(|(p, q)| p != q).unwrap_or(0) / 4;
            if y0 == usize::MAX {
                y0 = y;
            }
            y1 = y + 1;
            x0 = x0.min(first);
            x1 = x1.max(last + 1);
        }
        if y0 == usize::MAX {
            None
        } else {
            Some(PixelRect {
                x: x0 as u32,
                y: y0 as u32,
                w: (x1 - x0) as u32,
                h: (y1 - y0) as u32,
            })
        }
    }

    pub fn pack_dirty(&mut self, format: PixelFormat, scratch: &mut Vec<u32>) -> Option<PixelRect> {
        let rect = self.dirty();
        self.stats.dirty = rect.unwrap_or_default();
        self.stats.blitted_pixels = 0;
        let r = rect?;
        scratch.clear();
        scratch.reserve((r.w * r.h) as usize);
        for y in r.y as usize..(r.y + r.h) as usize {
            let src = &self.back
                [(y * self.w + r.x as usize) * 4..(y * self.w + (r.x + r.w) as usize) * 4];
            let px = src.as_chunks::<4>().0.iter();
            match format {
                PixelFormat::Rgb => scratch
                    .extend(px.map(|s| s[0] as u32 | (s[1] as u32) << 8 | (s[2] as u32) << 16)),
                PixelFormat::Bgr => scratch
                    .extend(px.map(|s| s[2] as u32 | (s[1] as u32) << 8 | (s[0] as u32) << 16)),
                PixelFormat::Bitmask { .. } => {
                    scratch.extend(px.map(|s| format.pack(s[0], s[1], s[2])))
                }
            }
        }
        self.stats.blitted_pixels = scratch.len();
        let (front, back) = (&mut self.front, &self.back);
        front.copy_from_slice(back);
        self.first = false;
        Some(r)
    }

    pub fn present(
        &mut self,
        out: &mut [u32],
        stride_px: usize,
        format: PixelFormat,
    ) -> Option<PixelRect> {
        let mut scratch = Vec::new();
        let r = self.pack_dirty(format, &mut scratch)?;
        for (row, src) in scratch.chunks_exact(r.w as usize).enumerate() {
            let at = (r.y as usize + row) * stride_px + r.x as usize;
            out[at..at + r.w as usize].copy_from_slice(src);
        }
        Some(r)
    }

    pub fn invalidate(&mut self) {
        self.first = true;
    }
}

impl TextureUpload for Soft {
    fn create_texture(&mut self, w: u32, h: u32, rgba: &[u8]) -> TextureId {
        let id = (TextureId::WHITE.0 + 1..TextureId::GLASS.0)
            .map(TextureId)
            .find(|id| !self.textures.contains_key(&id.0))
            .unwrap_or(TextureId::WHITE);
        self.set_texture(
            id,
            Texture {
                w,
                h,
                rgba: rgba.to_vec(),
            },
        );
        id
    }

    fn remove_texture(&mut self, id: TextureId) {
        Soft::remove_texture(self, id)
    }

    fn max_texture_side(&self) -> u32 {
        i32::MAX as u32
    }
}

impl TextMeasurer for Soft {
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> TextMetrics {
        text::measure(&self.fonts, text, style)
    }
}
