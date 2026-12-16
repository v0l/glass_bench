use glass_bench_paint::{Color, Painter, Rect, TextureUpload, cover_uv};

use crate::cache::{SvgCache, SvgSlot};
use crate::image::{SvgError, SvgImage};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SvgFit {
    #[default]
    Contain,
    Cover,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgPlan {
    pub rect: Rect,
    pub uv: Rect,
    pub px: (u32, u32),
}

fn device_px(len: f32) -> u32 {
    (len + 0.5).max(1.0) as u32
}

pub fn plan(svg: &SvgImage, rect: Rect, fit: SvgFit, device_scale: f32) -> SvgPlan {
    let (iw, ih) = svg.size();
    let (inv_w, inv_h) = svg.inverse_size();
    let full = Rect::new(0.0, 0.0, 1.0, 1.0);
    match fit {
        SvgFit::Contain => {
            let k = (rect.w * inv_w).min(rect.h * inv_h);
            let (w, h) = (iw * k, ih * k);
            let r = Rect::new(
                rect.x + (rect.w - w) * 0.5,
                rect.y + (rect.h - h) * 0.5,
                w,
                h,
            );
            SvgPlan {
                rect: r,
                uv: full,
                px: (device_px(w * device_scale), device_px(h * device_scale)),
            }
        }
        SvgFit::Cover => {
            let k = (rect.w * inv_w).max(rect.h * inv_h);
            let px = (
                device_px(iw * k * device_scale),
                device_px(ih * k * device_scale),
            );
            SvgPlan {
                rect,
                uv: cover_uv(px, rect.w / rect.h.max(f32::MIN_POSITIVE), (0.5, 0.5)),
                px,
            }
        }
    }
}

pub fn tint_for(svg: &SvgImage, color: Color) -> Color {
    match svg.color() {
        crate::SvgColor::Mono => color,
        crate::SvgColor::Own => Color::WHITE.alpha(color.a),
    }
}

pub trait SvgPaint {
    #[allow(clippy::too_many_arguments)]
    fn svg(
        &mut self,
        up: &mut dyn TextureUpload,
        cache: &mut SvgCache,
        svg: &SvgImage,
        rect: Rect,
        fit: SvgFit,
        tint: Color,
    ) -> Result<SvgPlan, SvgError>;

    fn svg_slot(
        &mut self,
        slot: &mut SvgSlot,
        up: &mut dyn TextureUpload,
        cache: &mut SvgCache,
        rect: Rect,
        fit: SvgFit,
        tint: Color,
    ) -> Result<(), SvgError>;
}

impl SvgPaint for Painter {
    fn svg(
        &mut self,
        up: &mut dyn TextureUpload,
        cache: &mut SvgCache,
        svg: &SvgImage,
        rect: Rect,
        fit: SvgFit,
        tint: Color,
    ) -> Result<SvgPlan, SvgError> {
        let p = plan(svg, rect, fit, self.current_transform().s);
        let tex = cache.texture(up, svg, p.px.0, p.px.1)?;
        self.image(tex, p.rect, 0.0, p.uv, tint_for(svg, tint));
        Ok(p)
    }

    fn svg_slot(
        &mut self,
        slot: &mut SvgSlot,
        up: &mut dyn TextureUpload,
        cache: &mut SvgCache,
        rect: Rect,
        fit: SvgFit,
        tint: Color,
    ) -> Result<(), SvgError> {
        let scale = self.current_transform().s;
        if let Some(p) = slot.cached_plan(rect, fit, scale)
            && slot.is_fresh_for(p.px)
        {
            self.image(
                slot.texture(),
                p.rect,
                0.0,
                p.uv,
                tint_for(slot.image(), tint),
            );
            slot.touch();
            return Ok(());
        }
        let p = plan(slot.image(), rect, fit, scale);
        if !slot.is_fresh_for(p.px) {
            let image = slot.image().clone();
            *slot = cache.slot(up, &image, p.px.0, p.px.1)?;
        }
        slot.remember_plan(rect, fit, scale, p);
        slot.touch();
        self.image(
            slot.texture(),
            p.rect,
            0.0,
            p.uv,
            tint_for(slot.image(), tint),
        );
        Ok(())
    }
}
