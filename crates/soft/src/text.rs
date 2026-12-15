use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};
use glass_bench_paint::{LineWidth, TextAlign, TextMetrics, TextStyle, break_lines};

use crate::fmath::{floor, round};
use crate::raster::Canvas;

pub struct FontFace {
    pub weight: u16,
    pub font: FontRef<'static>,
}

#[derive(Default)]
pub struct Fonts {
    faces: Vec<FontFace>,
}

impl Fonts {
    pub fn new() -> Fonts {
        Fonts { faces: Vec::new() }
    }

    pub fn add(&mut self, weight: u16, data: &'static [u8]) -> bool {
        match FontRef::try_from_slice(data) {
            Ok(font) => {
                self.faces.push(FontFace { weight, font });
                true
            }
            Err(_) => false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    pub fn len(&self) -> usize {
        self.faces.len()
    }

    fn pick(&self, weight: u16) -> Option<usize> {
        self.faces
            .iter()
            .enumerate()
            .min_by_key(|(_, f)| (f.weight as i32 - weight as i32).abs())
            .map(|(i, _)| i)
    }

    fn scale(&self, face: usize, size: f32) -> PxScale {
        let f = &self.faces[face].font;
        let upm = f.units_per_em().unwrap_or(1000.0);
        PxScale::from(size * f.height_unscaled() / upm)
    }

    pub fn advance(&self, text: &str, size: f32, weight: u16) -> f32 {
        let Some(face) = self.pick(weight) else {
            return text.chars().count() as f32 * size * 0.5;
        };
        let font = self.faces[face].font.as_scaled(self.scale(face, size));
        let mut w = 0.0;
        let mut prev: Option<GlyphId> = None;
        for c in text.chars() {
            let id = font.glyph_id(c);
            if let Some(p) = prev {
                w += font.kern(p, id);
            }
            w += font.h_advance(id);
            prev = Some(id);
        }
        w
    }

    fn vertical(&self, face: usize, size: f32) -> (f32, f32) {
        let font = self.faces[face].font.as_scaled(self.scale(face, size));
        (font.ascent(), -font.descent())
    }
}

struct Natural<'a>(&'a Fonts);

impl LineWidth for Natural<'_> {
    fn line_width(&mut self, text: &str, style: &TextStyle) -> f32 {
        self.0.advance(text, style.size, style.weight)
    }
}

pub fn layout_lines(fonts: &Fonts, text: &str, style: &TextStyle) -> Vec<String> {
    if style.max_width.is_some() && !style.keep_edge_spaces {
        break_lines(&mut Natural(fonts), text, style)
    } else {
        text.split('\n').map(|l| l.to_string()).collect()
    }
}

pub fn measure(fonts: &Fonts, text: &str, style: &TextStyle) -> TextMetrics {
    let lines = layout_lines(fonts, text, style);
    let mut width: f32 = 0.0;
    for l in &lines {
        width = width.max(fonts.advance(l, style.size, style.weight));
    }
    let leading = style.size * style.line_height;
    let n = lines.len();
    let truncated = style.max_lines > 0
        && n >= style.max_lines
        && fonts.advance(text, style.size, style.weight)
            > style.max_width.unwrap_or(f32::MAX) * style.max_lines as f32 * 0.98;
    TextMetrics {
        width,
        height: n as f32 * leading,
        lines: n,
        truncated,
    }
}

struct Bitmap {
    left: i32,
    top: i32,
    w: u32,
    h: u32,
    cov: Vec<u8>,
}

#[derive(Default)]
pub struct GlyphCache {
    map: BTreeMap<(usize, u16, u32, u8), Option<Bitmap>>,
}

#[derive(Clone, Copy, Default)]
pub struct TextCounts {
    pub glyphs: usize,
    pub rasterised: usize,
    pub pixels: usize,
}

const SUBPIXELS: f32 = 4.0;

impl GlyphCache {
    fn get(
        &mut self,
        fonts: &Fonts,
        face: usize,
        id: GlyphId,
        px: f32,
        sub: u8,
        rasterised: &mut usize,
    ) -> Option<&Bitmap> {
        if self.map.len() > 4096 {
            self.map.clear();
        }
        let key = (face, id.0, (px * 64.0) as u32, sub);
        self.map
            .entry(key)
            .or_insert_with(|| {
                *rasterised += 1;
                let font = &fonts.faces[face].font;
                let glyph = id.with_scale_and_position(
                    fonts.scale(face, px),
                    ab_glyph::point(sub as f32 / SUBPIXELS, 0.0),
                );
                let og = font.outline_glyph(glyph)?;
                let b = og.px_bounds();
                let w = (b.max.x - b.min.x) as u32;
                let h = (b.max.y - b.min.y) as u32;
                let mut cov = alloc::vec![0u8; (w * h) as usize];
                og.draw(|x, y, c| {
                    let c = if c > 1.0 { 1.0 } else { c };
                    cov[(y * w + x) as usize] = (c * 255.0 + 0.5) as u8;
                });
                Some(Bitmap {
                    left: b.min.x as i32,
                    top: b.min.y as i32,
                    w,
                    h,
                    cov,
                })
            })
            .as_ref()
    }
}

pub struct TextDraw<'a> {
    pub text: &'a str,
    pub style: &'a TextStyle,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub clip: [f32; 4],
}

pub fn draw_text(
    canvas: &mut Canvas,
    fonts: &Fonts,
    cache: &mut GlyphCache,
    t: &TextDraw,
) -> TextCounts {
    let mut counts = TextCounts::default();
    let style = t.style;
    if style.color.a <= 0.0 {
        return counts;
    }
    let Some(face) = fonts.pick(style.weight) else {
        return counts;
    };
    let lines = layout_lines(fonts, t.text, style);
    let leading = style.size * style.line_height;
    let px = style.size * t.scale;
    let (asc, desc) = fonts.vertical(face, style.size);
    let glyph_h = asc + desc;
    let cx0 = floor(t.clip[0] + 0.5) as i32;
    let cy0 = floor(t.clip[1] + 0.5) as i32;
    let cx1 = floor((t.clip[0] + t.clip[2]).min(1.0e8) + 0.5) as i64;
    let cy1 = floor((t.clip[1] + t.clip[3]).min(1.0e8) + 0.5) as i64;
    let cx1 = cx1.min(canvas.w as i64) as i32;
    let cy1 = cy1.min(canvas.h as i64) as i32;
    let cx0 = cx0.max(0);
    let cy0 = cy0.max(0);
    let font = fonts.faces[face].font.as_scaled(fonts.scale(face, px));
    for (li, line) in lines.iter().enumerate() {
        let lw = fonts.advance(line, style.size, style.weight);
        let slack = (style.max_width.unwrap_or(lw) - lw).max(0.0);
        let dx = match style.align {
            TextAlign::Left => 0.0,
            TextAlign::Center => slack * 0.5,
            TextAlign::Right => slack,
        };
        let base_y = t.y + (li as f32 * leading + (leading - glyph_h) * 0.5 + asc) * t.scale;
        let base_y = round(base_y) as i32;
        let mut pen = t.x + dx * t.scale;
        let mut prev: Option<GlyphId> = None;
        for c in line.chars() {
            let id = font.glyph_id(c);
            if let Some(p) = prev {
                pen += font.kern(p, id);
            }
            prev = Some(id);
            let whole = floor(pen);
            let sub = (floor((pen - whole) * SUBPIXELS)).clamp(0.0, SUBPIXELS - 1.0) as u8;
            let adv = font.h_advance(id);
            counts.glyphs += 1;
            let bitmap = cache.get(fonts, face, id, px, sub, &mut counts.rasterised);
            if let Some(bm) = bitmap {
                let ox = whole as i32 + bm.left;
                let oy = base_y + bm.top;
                for gy in 0..bm.h as i32 {
                    let y = oy + gy;
                    if y < cy0 || y >= cy1 {
                        continue;
                    }
                    for gx in 0..bm.w as i32 {
                        let x = ox + gx;
                        if x < cx0 || x >= cx1 {
                            continue;
                        }
                        let cv = bm.cov[(gy as u32 * bm.w + gx as u32) as usize];
                        if cv == 0 {
                            continue;
                        }
                        counts.pixels += 1;
                        let a = cv as f32 * (1.0 / 255.0) * style.color.a;
                        canvas.blend(x, y, style.color.r, style.color.g, style.color.b, a);
                    }
                }
            }
            pen += adv;
        }
    }
    counts
}
