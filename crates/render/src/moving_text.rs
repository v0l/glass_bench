use std::collections::HashMap;

use glyphon::{
    CacheKey, ContentType, CustomGlyph, FontSystem, LayoutGlyph, RasterizeCustomGlyphRequest,
    RasterizedCustomGlyph, SwashCache, SwashContent,
};

struct Slot {
    left: i32,
    top: i32,
    width: u16,
    height: u16,
    content: ContentType,
    data: Vec<u8>,
}

#[derive(Default)]
pub(crate) struct MovingGlyphs {
    ids: HashMap<CacheKey, Option<u16>>,
    slots: Vec<Slot>,
    bytes: usize,
}

impl MovingGlyphs {
    pub(crate) fn is_over(&self, max_bytes: usize) -> bool {
        self.bytes > max_bytes || !self.has_room()
    }

    pub(crate) fn has_room(&self) -> bool {
        self.slots.len() <= u16::MAX as usize
    }

    fn slot(
        &mut self,
        key: CacheKey,
        fonts: &mut FontSystem,
        swash: &mut SwashCache,
    ) -> Option<u16> {
        if let Some(id) = self.ids.get(&key) {
            return *id;
        }
        let id = swash
            .get_image_uncached(fonts, key)
            .filter(|i| i.placement.width > 0 && i.placement.height > 0)
            .and_then(|image| {
                let id = u16::try_from(self.slots.len()).ok()?;
                self.bytes += image.data.len();
                self.slots.push(Slot {
                    left: image.placement.left,
                    top: image.placement.top,
                    width: image.placement.width as u16,
                    height: image.placement.height as u16,
                    content: match image.content {
                        SwashContent::Color => ContentType::Color,
                        SwashContent::Mask | SwashContent::SubpixelMask => ContentType::Mask,
                    },
                    data: image.data,
                });
                Some(id)
            });
        self.ids.insert(key, id);
        id
    }

    pub(crate) fn place(
        &mut self,
        glyph: &LayoutGlyph,
        origin: (f32, f32),
        line_y: f32,
        (scale, glyph_scale): (f32, f32),
        fonts: &mut FontSystem,
        swash: &mut SwashCache,
    ) -> Option<CustomGlyph> {
        let at = glyph.physical(origin, scale);
        let key = CacheKey {
            font_size_bits: (glyph.font_size * glyph_scale).to_bits(),
            ..at.cache_key
        };
        let id = self.slot(key, fonts, swash)?;
        let slot = &self.slots[id as usize];
        Some(CustomGlyph {
            id,
            left: (at.x + slot.left) as f32,
            top: ((line_y * scale).round() as i32 + at.y - slot.top) as f32,
            width: slot.width as f32,
            height: slot.height as f32,
            color: glyph.color_opt,
            snap_to_physical_pixel: true,
            metadata: glyph.metadata,
        })
    }

    pub(crate) fn image(&self, ask: RasterizeCustomGlyphRequest) -> Option<RasterizedCustomGlyph> {
        self.slots
            .get(ask.id as usize)
            .map(|s| RasterizedCustomGlyph {
                data: s.data.clone(),
                content_type: s.content,
            })
    }
}

pub(crate) fn moving_glyph_scale(size: f32, scale: f32) -> f32 {
    if size <= 0.0 {
        return scale;
    }
    (size * scale * 2.0).round().max(1.0) / (size * 2.0)
}

#[derive(Default)]
pub(crate) struct ScaleHistory {
    frame: u64,
    now: Vec<(u32, bool)>,
    before: Vec<(u32, bool)>,
}

impl ScaleHistory {
    pub(crate) fn is_moving(&mut self, scale: f32, frame: u64, since: u64) -> bool {
        if self.frame != frame {
            std::mem::swap(&mut self.now, &mut self.before);
            self.now.clear();
            if self.frame + 1 != frame || self.frame < since {
                self.before.clear();
            }
            self.frame = frame;
        }
        let bits = scale.to_bits();
        let changed = !self.before.is_empty() && self.before.iter().all(|(b, _)| *b != bits);
        self.now.push((bits, changed));
        changed && self.before.iter().any(|(_, moved)| *moved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moves(scales: &[f32]) -> Vec<bool> {
        let mut h = ScaleHistory::default();
        scales
            .iter()
            .zip(1..)
            .map(|(s, frame)| h.is_moving(*s, frame, 0))
            .collect()
    }

    #[test]
    fn a_scale_moves_only_after_two_changes_in_a_row_and_rests_when_it_repeats() {
        assert_eq!(
            moves(&[1.0, 1.0, 1.1, 1.1, 1.2, 1.3, 1.4, 1.4]),
            [false, false, false, false, false, true, true, false]
        );
    }

    #[test]
    fn a_resting_copy_of_moving_text_is_at_rest_in_any_order() {
        let mut h = ScaleHistory::default();
        for frame in 1..6 {
            let s = 1.0 + frame as f32 * 0.01;
            let order = if frame % 2 == 0 { [1.0, s] } else { [s, 1.0] };
            for scale in order {
                let moving = h.is_moving(scale, frame, 0);
                assert_eq!(moving, scale != 1.0 && frame > 2, "{frame} {scale}");
            }
        }
    }

    #[test]
    fn a_gap_or_a_new_view_forgets_the_motion() {
        let mut h = ScaleHistory::default();
        for (frame, since, want) in [
            (1, 0, false),
            (2, 0, false),
            (3, 0, true),
            (5, 0, false),
            (6, 0, false),
            (7, 0, true),
            (8, 8, false),
        ] {
            assert_eq!(h.is_moving(frame as f32, frame, since), want, "{frame}");
        }
    }

    #[test]
    fn a_moving_glyph_is_within_a_quarter_pixel_of_its_size() {
        for size in [9.0f32, 14.0, 21.3, 60.0] {
            for i in 0..500 {
                let scale = 0.5 + i as f32 * 0.003;
                let got = moving_glyph_scale(size, scale);
                assert!((size * (got - scale)).abs() <= 0.2501, "{size} {scale}");
            }
        }
    }
}
