use std::collections::HashMap;

use glass_bench_paint::{Color, Painter, Rect, TextureUpload};

use crate::cache::SvgCache;
use crate::image::{SvgColor, SvgError, SvgImage};
use crate::paint::{SvgFit, plan, tint_for};

pub struct SvgSet {
    images: HashMap<&'static str, SvgImage>,
    cache: SvgCache,
}

impl SvgSet {
    pub fn new(budget_bytes: usize) -> SvgSet {
        SvgSet {
            images: HashMap::new(),
            cache: SvgCache::new(budget_bytes),
        }
    }

    pub fn add(
        &mut self,
        name: &'static str,
        bytes: &[u8],
        color: SvgColor,
    ) -> Result<(), SvgError> {
        self.images.insert(name, SvgImage::parse(bytes, color)?);
        Ok(())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.images.contains_key(name)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        p: &mut Painter,
        up: &mut dyn TextureUpload,
        name: &str,
        rect: Rect,
        radius: f32,
        color: Color,
        device_scale: f32,
    ) -> Result<bool, SvgError> {
        let Some(svg) = self.images.get(name) else {
            return Ok(false);
        };
        let fit = plan(svg, rect, SvgFit::Contain, device_scale);
        let tex = self.cache.texture(up, svg, fit.px.0, fit.px.1)?;
        p.image(tex, fit.rect, radius, fit.uv, tint_for(svg, color));
        Ok(true)
    }
}
