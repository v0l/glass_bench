use glass_bench_core::Rect;
#[cfg(not(feature = "std"))]
use glass_bench_core::prelude::F32Math;
use glass_bench_paint::Painter;

use crate::theme::Skin;

#[derive(Clone, Debug, PartialEq)]
pub struct MeterLayout {
    pub area: Rect,
    pub count: usize,
    pub slot: f32,
    pub bar_w: f32,
}

impl MeterLayout {
    pub fn new(skin: &Skin, area: Rect, target_bar_w: f32) -> MeterLayout {
        let gap = skin.theme.chart.bar_gap_ratio;
        let target_slot = (target_bar_w / (1.0 - gap)).max(1.0);
        let count = ((area.w / target_slot).floor() as usize).max(1);
        let slot = area.w / count as f32;
        MeterLayout {
            area,
            count,
            slot,
            bar_w: slot * (1.0 - gap),
        }
    }

    pub fn bar_rect(&self, skin: &Skin, i: usize, level: f32) -> Rect {
        let min_h = skin.theme.chart.min_bar_h.min(self.area.h);
        let h = (self.area.h * level.clamp(0.0, 1.0)).max(min_h);
        let x = self.area.x + self.slot * i as f32 + (self.slot - self.bar_w) * 0.5;
        Rect::new(x, self.area.bottom() - h, self.bar_w, h)
    }
}

pub fn spectrum_bars(p: &mut Painter, skin: &Skin, layout: &MeterLayout, levels: &[f32]) {
    let th = &skin.theme;
    let t = &th.chart;
    let base = th.accent.mix(th.paper, t.line_mix).alpha(t.bar_alpha);
    for i in 0..layout.count {
        let level = levels.get(i).copied().unwrap_or(0.0);
        let r = layout.bar_rect(skin, i, level);
        p.fill(r, t.bar_radius.min(r.w * 0.5).min(r.h * 0.5), base);
    }
}
