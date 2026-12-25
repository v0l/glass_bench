#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub factor: f32,
    pub width_dp: f32,
    pub height_dp: f32,
}

pub const TOUCH_SLOP_DP: f32 = 8.0;
pub const POINTER_SLOP_DP: f32 = 4.0;
pub const MIN_TOUCH_DP: f32 = 44.0;
pub const COMPACT_WIDTH_DP: f32 = 700.0;
pub const EDGE_SWIPE_DP: f32 = 24.0;
pub const EDGE_SWIPE_TRAVEL_DP: f32 = 72.0;
pub const DOUBLE_TAP_DP: f32 = 16.0;

pub const SIZE_COMPACT_MAX_DP: f32 = 720.0;
pub const SIZE_MEDIUM_MAX_DP: f32 = 1020.0;
pub const SIZE_SIDE_NAV_MIN_DP: f32 = 1280.0;
pub const SIZE_LARGE_MIN_DP: f32 = 1600.0;
pub const SIZE_HUGE_MIN_DP: f32 = 2000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SizeClass {
    Compact,
    Medium,
    Expanded,
    Wide,
    Large,
    Huge,
}

impl SizeClass {
    pub fn of_width_dp(width_dp: f32) -> SizeClass {
        if width_dp <= SIZE_COMPACT_MAX_DP {
            SizeClass::Compact
        } else if width_dp <= SIZE_MEDIUM_MAX_DP {
            SizeClass::Medium
        } else if width_dp < SIZE_SIDE_NAV_MIN_DP {
            SizeClass::Expanded
        } else if width_dp < SIZE_LARGE_MIN_DP {
            SizeClass::Wide
        } else if width_dp < SIZE_HUGE_MIN_DP {
            SizeClass::Large
        } else {
            SizeClass::Huge
        }
    }

    pub fn side_nav(self) -> bool {
        self >= SizeClass::Wide
    }

    pub fn columns(self) -> usize {
        match self {
            SizeClass::Compact => 1,
            SizeClass::Medium => 2,
            SizeClass::Expanded | SizeClass::Wide => 4,
            SizeClass::Large => 6,
            SizeClass::Huge => 8,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SizeClass::Compact => "compact",
            SizeClass::Medium => "medium",
            SizeClass::Expanded => "expanded",
            SizeClass::Wide => "wide",
            SizeClass::Large => "large",
            SizeClass::Huge => "huge",
        }
    }
}

impl Scale {
    pub fn size_class(&self) -> SizeClass {
        SizeClass::of_width_dp(self.width_dp)
    }

    pub fn touch_slop(&self) -> f32 {
        self.px(TOUCH_SLOP_DP)
    }

    pub fn pointer_slop(&self) -> f32 {
        self.px(POINTER_SLOP_DP)
    }

    pub fn min_touch(&self) -> f32 {
        self.px(MIN_TOUCH_DP)
    }

    pub fn fit(window_w: f32, window_h: f32, design_h: f32, min_w: f32) -> Scale {
        let window_w = window_w.max(1.0);
        let window_h = window_h.max(1.0);
        let factor = (window_h / design_h).min(window_w / min_w);
        Scale {
            factor,
            width_dp: window_w / factor,
            height_dp: window_h / factor,
        }
    }

    pub fn fit_touch(
        window_w: f32,
        window_h: f32,
        design_h: f32,
        min_w: f32,
        density: f32,
    ) -> Scale {
        let fit = Scale::fit(window_w, window_h, design_h, min_w);
        let density = if density.is_finite() && density > 0.0 {
            density
        } else {
            1.0
        };
        let factor = fit.factor.max(density);
        Scale {
            factor,
            width_dp: fit.width_dp * fit.factor / factor,
            height_dp: fit.height_dp * fit.factor / factor,
        }
    }

    pub fn px(&self, dp: f32) -> f32 {
        dp * self.factor
    }

    pub fn dp(&self, px: f32) -> f32 {
        px / self.factor
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESIGN_H: f32 = 1080.0;
    const MIN_W: f32 = 1500.0;

    #[test]
    fn the_design_canvas_is_one_to_one() {
        let s = Scale::fit(1920.0, 1080.0, DESIGN_H, MIN_W);
        assert_eq!(s.factor, 1.0);
        assert_eq!(s.px(96.0), 96.0);
    }

    #[test]
    fn size_class_follows_the_web_breakpoints() {
        let at = SizeClass::of_width_dp;
        assert_eq!(at(390.0), SizeClass::Compact);
        assert_eq!(at(720.0), SizeClass::Compact);
        assert_eq!(at(721.0), SizeClass::Medium);
        assert_eq!(at(1020.0), SizeClass::Medium);
        assert_eq!(at(1021.0), SizeClass::Expanded);
        assert_eq!(at(1279.0), SizeClass::Expanded);
        assert_eq!(at(1280.0), SizeClass::Wide);
        assert_eq!(at(1599.0), SizeClass::Wide);
        assert_eq!(at(1600.0), SizeClass::Large);
        assert_eq!(at(1999.0), SizeClass::Large);
        assert_eq!(at(2000.0), SizeClass::Huge);
    }

    #[test]
    fn size_class_columns_and_side_nav() {
        let cols = [390.0, 900.0, 1100.0, 1280.0, 1920.0, 2560.0]
            .map(|w| SizeClass::of_width_dp(w).columns());
        assert_eq!(cols, [1, 2, 4, 4, 6, 8]);
        assert!(!SizeClass::Expanded.side_nav());
        assert!(SizeClass::Wide.side_nav());
    }

    #[test]
    fn size_class_uses_dp_not_pixels() {
        let s = Scale {
            factor: 2.0,
            width_dp: 2560.0 / 2.0,
            height_dp: 800.0,
        };
        assert_eq!(s.size_class(), SizeClass::Wide);
    }

    #[test]
    fn four_k_doubles_and_720p_shrinks() {
        let k = Scale::fit(3840.0, 2160.0, DESIGN_H, MIN_W);
        assert_eq!(k.factor, 2.0);
        assert_eq!(k.width_dp, 1920.0);
        let hd = Scale::fit(1280.0, 720.0, DESIGN_H, MIN_W);
        assert!((hd.factor - 720.0 / 1080.0).abs() < 1e-6);
    }

    #[test]
    fn touch_sizes_follow_the_scale() {
        let hd = Scale::fit(1280.0, 720.0, DESIGN_H, MIN_W);
        assert!((hd.touch_slop() - TOUCH_SLOP_DP * hd.factor).abs() < 1e-5);
        assert!((hd.min_touch() - MIN_TOUCH_DP * hd.factor).abs() < 1e-5);
        let k = Scale::fit(3840.0, 2160.0, DESIGN_H, MIN_W);
        assert!(k.touch_slop() > hd.touch_slop());
    }

    #[test]
    fn a_touch_screen_never_shrinks_a_target_below_its_density() {
        for (w, h, density, class) in [
            (390.0, 844.0, 1.0, SizeClass::Compact),
            (1008.0, 2244.0, 2.625, SizeClass::Compact),
            (1280.0, 800.0, 1.0, SizeClass::Wide),
        ] {
            let s = Scale::fit_touch(w, h, DESIGN_H, MIN_W, density);
            assert_eq!(s.factor, density, "{w}x{h}");
            assert!(s.min_touch() >= MIN_TOUCH_DP * density);
            assert!((s.px(s.width_dp) - w).abs() < 1e-3);
            assert!((s.px(s.height_dp) - h).abs() < 1e-3);
            assert_eq!(s.size_class(), class, "{w}x{h}");
        }
    }

    #[test]
    fn a_large_screen_keeps_its_fitted_scale() {
        for density in [1.0, 0.0, f32::NAN] {
            let s = Scale::fit_touch(3840.0, 2160.0, DESIGN_H, MIN_W, density);
            assert_eq!(s, Scale::fit(3840.0, 2160.0, DESIGN_H, MIN_W));
        }
    }

    #[test]
    fn a_portrait_phone_is_limited_by_its_width() {
        let s = Scale::fit(1080.0, 1920.0, DESIGN_H, MIN_W);
        assert!((s.factor - 0.72).abs() < 1e-6);
        assert!(s.height_dp > DESIGN_H);
        assert!((s.dp(s.px(10.0)) - 10.0).abs() < 1e-5);
    }
}
