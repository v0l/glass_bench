use glass_bench_core::Color;
use glass_bench_ui::contrast_ratio;

pub const WCAG_NORMAL_TEXT: f32 = 4.5;
pub const WCAG_LARGE_TEXT: f32 = glass_bench_ui::READABLE_LARGE;
pub const WCAG_NON_TEXT: f32 = 3.0;

pub const LARGE_TEXT_PX: f32 = 24.0;
pub const LARGE_BOLD_TEXT_PX: f32 = 18.66;
pub const BOLD_WEIGHT: u16 = 700;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContrastKind {
    Normal,
    Large,
    NonText,
}

impl ContrastKind {
    pub fn needed(self) -> f32 {
        match self {
            ContrastKind::Normal => WCAG_NORMAL_TEXT,
            ContrastKind::Large => WCAG_LARGE_TEXT,
            ContrastKind::NonText => WCAG_NON_TEXT,
        }
    }

    pub fn for_text(size_dp: f32, weight: u16) -> ContrastKind {
        if size_dp >= LARGE_TEXT_PX || (weight >= BOLD_WEIGHT && size_dp >= LARGE_BOLD_TEXT_PX) {
            ContrastKind::Large
        } else {
            ContrastKind::Normal
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub from: Color,
    pub to: Color,
}

impl Fill {
    pub fn flat(color: Color) -> Fill {
        Fill {
            from: color,
            to: color,
        }
    }

    pub fn gradient(from: Color, to: Color) -> Fill {
        Fill { from, to }
    }

    pub fn mean(&self) -> Color {
        self.from.mix(self.to, 0.5)
    }
}

pub fn over(top: Color, below: Color) -> Color {
    let a = top.a.clamp(0.0, 1.0);
    let out_a = a + below.a * (1.0 - a);
    if out_a <= 0.0 {
        return Color::TRANSPARENT;
    }
    let mix = |t: f32, b: f32| (t * a + b * below.a * (1.0 - a)) / out_a;
    Color::new(
        mix(top.r, below.r),
        mix(top.g, below.g),
        mix(top.b, below.b),
        out_a,
    )
}

pub fn effective_background_over(base: Color, under: &[Fill]) -> Color {
    under.iter().fold(base, |acc, f| over(f.mean(), acc))
}

pub fn effective_background(under: &[Fill]) -> Color {
    effective_background_over(Color::BLACK, under)
}

pub fn contrast(fg: Color, bg: Color) -> f32 {
    let bg = over(bg, Color::BLACK);
    let fg = over(fg, bg);
    contrast_ratio(fg, bg)
}

pub fn contrast_ok(fg: Color, bg: Color, kind: ContrastKind) -> bool {
    contrast(fg, bg) >= kind.needed()
}
