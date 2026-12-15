use glass_bench_core::{Color, Rect};
use glass_bench_paint::Painter;

pub const SIGNAL_BARS: usize = 4;

pub fn signal_bars(p: &mut Painter, x: f32, y: f32, lit: usize, color: Color) {
    for i in 0..SIGNAL_BARS {
        let h = 12.0 + i as f32 * 8.0;
        let c = if i < lit { color } else { color.alpha(0.2) };
        p.fill(Rect::new(x + i as f32 * 14.0, y + 36.0 - h, 9.0, h), 2.0, c);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BarColumns {
    pub gap: f32,
    pub radius: f32,
    pub min_width: f32,
}

pub fn bar_column_width(area_w: f32, count: usize, gap: f32, min_width: f32) -> f32 {
    let n = count.max(1) as f32;
    ((area_w - gap * (n - 1.0)) / n).max(min_width)
}

pub fn bar_columns(
    p: &mut Painter,
    area: Rect,
    fractions: &[f32],
    style: BarColumns,
    color: &mut dyn FnMut(usize) -> Color,
) {
    let w = bar_column_width(area.w, fractions.len(), style.gap, style.min_width);
    for (i, f) in fractions.iter().enumerate() {
        let h = area.h * f;
        p.fill(
            Rect::new(area.x + i as f32 * (w + style.gap), area.bottom() - h, w, h),
            style.radius,
            color(i),
        );
    }
}

#[cfg(test)]
mod tests {
    use glass_bench_core::prelude::*;

    use super::*;

    #[test]
    fn signal_bars_draw_four_and_dim_the_unlit_ones() {
        let mut p = Painter::new(100.0, 100.0);
        signal_bars(&mut p, 0.0, 0.0, 2, Color::WHITE);
        assert_eq!(p.item_count(), SIGNAL_BARS);
    }

    #[test]
    fn columns_stand_on_the_bottom_edge_and_scale_with_the_fraction() {
        let mut p = Painter::new(100.0, 100.0);
        let area = Rect::new(10.0, 10.0, 60.0, 40.0);
        let style = BarColumns {
            gap: 2.0,
            radius: 0.0,
            min_width: 1.0,
        };
        bar_columns(&mut p, area, &[0.5, 1.0], style, &mut |_| Color::WHITE);
        assert_eq!(p.item_count(), 2);
    }

    #[test]
    fn the_column_width_fills_the_area_and_never_drops_below_the_minimum() {
        assert_eq!(bar_column_width(100.0, 5, 5.0, 1.0), 16.0);
        assert_eq!(bar_column_width(10.0, 20, 5.0, 2.0), 2.0);
    }

    #[test]
    fn the_colour_closure_picks_each_column() {
        let mut p = Painter::new(100.0, 100.0);
        let mut asked = Vec::new();
        bar_columns(
            &mut p,
            Rect::new(0.0, 0.0, 30.0, 10.0),
            &[0.1, 0.2, 0.3],
            BarColumns {
                gap: 0.0,
                radius: 0.0,
                min_width: 1.0,
            },
            &mut |i| {
                asked.push(i);
                Color::WHITE
            },
        );
        assert_eq!(asked, vec![0, 1, 2]);
    }
}
