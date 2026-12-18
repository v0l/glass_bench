use glass_bench_core::Rect;
use glass_bench_render::Painter;
use glass_bench_ui::*;

fn skin() -> Skin {
    Skin::new(Theme::cinema())
}

#[test]
fn bar_count_follows_the_width() {
    let s = skin();
    let narrow = MeterLayout::new(&s, Rect::new(0.0, 0.0, 390.0, 100.0), 10.0);
    let wide = MeterLayout::new(&s, Rect::new(0.0, 0.0, 1920.0, 100.0), 10.0);
    assert!(wide.count > narrow.count * 3);
    assert!((narrow.slot * narrow.count as f32 - 390.0).abs() < 0.01);
}

#[test]
fn bars_fill_the_area_without_overlap() {
    let s = skin();
    let area = Rect::new(20.0, 10.0, 640.0, 120.0);
    let l = MeterLayout::new(&s, area, 8.0);
    let mut last = area.x;
    for i in 0..l.count {
        let r = l.bar_rect(&s, i, 1.0);
        assert!(r.x >= last - 0.001 && r.right() <= area.right() + 0.001);
        assert!((r.h - area.h).abs() < 0.001);
        last = r.right();
    }
}

#[test]
fn level_sets_height_and_silence_keeps_the_minimum() {
    let s = skin();
    let l = MeterLayout::new(&s, Rect::new(0.0, 0.0, 200.0, 100.0), 10.0);
    assert!((l.bar_rect(&s, 0, 0.5).h - 50.0).abs() < 0.001);
    assert!((l.bar_rect(&s, 0, 0.0).h - s.theme.chart.min_bar_h).abs() < 0.001);
    assert!((l.bar_rect(&s, 0, 7.0).h - 100.0).abs() < 0.001);
}

#[test]
fn painting_accepts_short_and_empty_levels() {
    let s = skin();
    let l = MeterLayout::new(&s, Rect::new(0.0, 0.0, 200.0, 100.0), 10.0);
    let mut p = Painter::new(200.0, 100.0);
    spectrum_bars(&mut p, &s, &l, &[]);
    spectrum_bars(&mut p, &s, &l, &[0.3, 0.9]);
}
