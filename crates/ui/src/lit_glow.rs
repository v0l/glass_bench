use core::f32::consts::TAU;

use glass_bench_core::Rect;
#[cfg(not(feature = "std"))]
use glass_bench_core::prelude::F32Math;
use glass_bench_paint::{Painter, QualityProfile};

use crate::theme::Skin;

pub fn lit_level(s: &Skin, q: &QualityProfile, intensity: f32, clock: f32) -> f32 {
    let t = &s.theme.plan;
    let calm = s.theme.reduced_motion || !q.ambient_motion;
    let breath = if calm {
        1.0
    } else {
        1.0 - t.breath_depth * (0.5 - 0.5 * (TAU * clock / t.breath_period).cos())
    };
    intensity.clamp(0.0, 1.0) * t.lit_alpha * breath
}

pub fn lit_glow(
    p: &mut Painter,
    s: &Skin,
    q: &QualityProfile,
    rect: Rect,
    radius: f32,
    intensity: f32,
    clock: f32,
) {
    let level = lit_level(s, q, intensity, clock);
    if level <= 0.002 {
        return;
    }
    let t = &s.theme.plan;
    if q.glow {
        p.radial(
            rect,
            radius,
            t.lit_color.alpha(level),
            t.lit_color.alpha(0.0),
        );
    } else {
        p.fill(rect, radius, t.lit_color.alpha(level * t.lit_flat_share));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use glass_bench_paint::Quality;

    fn skin() -> Skin {
        Skin::new(Theme::cinema())
    }

    #[test]
    fn intensity_zero_draws_nothing_and_one_reaches_the_token_alpha() {
        let s = skin();
        let q = Quality::High.profile();
        let mut p = Painter::new(100.0, 100.0);
        lit_glow(
            &mut p,
            &s,
            &q,
            Rect::new(0.0, 0.0, 100.0, 100.0),
            8.0,
            0.0,
            0.0,
        );
        assert_eq!(p.item_count(), 0);
        let top = lit_level(&s, &q, 1.0, 0.0);
        assert!((top - s.theme.plan.lit_alpha).abs() < 1e-6);
        assert!(lit_level(&s, &q, 7.0, 0.0) <= top + 1e-6);
        assert!(lit_level(&s, &q, 0.5, 0.0) < top);
    }

    #[test]
    fn reduced_motion_and_low_quality_hold_the_glow_still() {
        let s = skin();
        let high = Quality::High.profile();
        let period = s.theme.plan.breath_period;
        assert!(lit_level(&s, &high, 1.0, 0.0) != lit_level(&s, &high, 1.0, period * 0.5));
        let calm = Skin::new(Theme::cinema().with_reduced_motion(true));
        assert_eq!(
            lit_level(&calm, &high, 1.0, 0.0),
            lit_level(&calm, &high, 1.0, period * 0.5)
        );
        let low = Quality::Low.profile();
        assert_eq!(
            lit_level(&s, &low, 1.0, 0.0),
            lit_level(&s, &low, 1.0, period * 0.5)
        );
    }

    #[test]
    fn low_quality_swaps_the_radial_for_one_flat_fill() {
        let s = skin();
        let rect = Rect::new(0.0, 0.0, 60.0, 60.0);
        let mut hi = Painter::new(100.0, 100.0);
        lit_glow(&mut hi, &s, &Quality::High.profile(), rect, 8.0, 1.0, 0.0);
        let mut lo = Painter::new(100.0, 100.0);
        lit_glow(&mut lo, &s, &Quality::Low.profile(), rect, 8.0, 1.0, 0.0);
        assert_eq!(hi.item_count(), 1);
        assert_eq!(lo.item_count(), 1);
        assert!(hi.dump() != lo.dump());
        assert!(lo.panel_rects().len() == 1 && hi.panel_rects().is_empty());
    }
}
