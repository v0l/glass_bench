mod common;

use common::*;
use glass_bench_paint::Quality;
use glass_bench_soft::Soft;

const SHAPES_MAX_LEVELS: u32 = 2;
const SHAPES_MEAN: f64 = 0.05;
const WIDGETS_MEAN: f64 = 0.75;

#[test]
fn two_wgpu_runs_and_msaa_settings_bound_the_noise() {
    let mut r1 = wgpu_renderer(Some(1));
    let mut r1b = wgpu_renderer(Some(1));
    let mut r4 = wgpu_renderer(Some(4));
    for p in [shapes_scene(), widgets_scene(&mut r1)] {
        let a = wgpu_pixels(&mut r1, &p);
        let b = wgpu_pixels(&mut r1b, &p);
        let c = wgpu_pixels(&mut r4, &p);
        assert_eq!(max_abs(&a, &b), 0);
        assert!(max_abs(&a, &c) <= 1);
    }
}

#[test]
fn soft_shapes_match_wgpu_within_two_levels() {
    let mut r = wgpu_renderer(Some(1));
    let mut soft = Soft::new(W, H, Quality::Low, fonts());
    let p = shapes_scene();
    let a = wgpu_pixels(&mut r, &p);
    let s = soft_pixels(&mut soft, &p);
    assert!(max_abs(&a, &s) <= SHAPES_MAX_LEVELS, "{}", max_abs(&a, &s));
    assert!(mean_abs(&a, &s) <= SHAPES_MEAN, "{}", mean_abs(&a, &s));
}

#[test]
fn soft_widgets_match_wgpu_in_mean() {
    let mut r = wgpu_renderer(Some(1));
    let mut soft = Soft::new(W, H, Quality::Low, fonts());
    let p = widgets_scene(&mut r);
    let a = wgpu_pixels(&mut r, &p);
    let s = soft_pixels(&mut soft, &p);
    assert!(mean_abs(&a, &s) <= WIDGETS_MEAN, "{}", mean_abs(&a, &s));
}

#[test]
fn soft_text_measures_like_wgpu_within_a_pixel_per_word() {
    use glass_bench_paint::{TextMeasurer, TextStyle};
    let mut r = wgpu_renderer(Some(1));
    let mut soft = Soft::new(W, H, Quality::Low, fonts());
    for (text, size, weight) in [
        ("Start", 20.0, 700),
        ("hello world", 22.0, 400),
        ("Dashboard", 40.0, 500),
    ] {
        let st = TextStyle::new(size, weight, glass_bench_paint::Color::WHITE)
            .width(100000.0)
            .lines(1);
        let a = TextMeasurer::measure_text(&mut r, text, &st).width;
        let b = soft.measure_text(text, &st).width;
        assert!(
            (a - b).abs() <= text.split(' ').count() as f32 + 1.0,
            "{text} {a} {b}"
        );
    }
}

#[test]
fn present_writes_every_pixel_format_and_only_the_dirty_rect() {
    use glass_bench_paint::Painter;
    use glass_bench_soft::PixelFormat;
    let mut soft = Soft::new(64, 32, Quality::Low, fonts());
    let mut p = Painter::new(64.0, 32.0);
    p.fill(
        glass_bench_paint::Rect::new(0.0, 0.0, 64.0, 32.0),
        0.0,
        glass_bench_paint::Color::new(1.0, 0.0, 0.0, 1.0),
    );
    soft.render(&p);
    let mut out = vec![0u32; 70 * 32];
    soft.present(&mut out, 70, PixelFormat::Rgb);
    assert_eq!(out[0], 0x0000ff);
    soft.render(&p);
    assert!(soft.present(&mut out, 70, PixelFormat::Rgb).is_none());
    p.fill(
        glass_bench_paint::Rect::new(8.0, 4.0, 10.0, 6.0),
        0.0,
        glass_bench_paint::Color::new(0.0, 1.0, 0.0, 1.0),
    );
    soft.render(&p);
    let r = soft.present(&mut out, 70, PixelFormat::Bgr).unwrap();
    assert_eq!((r.x, r.y, r.w, r.h), (8, 4, 10, 6));
    assert_eq!(out[5 * 70 + 9], 0x00ff00);
    assert_eq!(out[0], 0x0000ff);
    let mask = PixelFormat::Bitmask {
        red: 0xf800,
        green: 0x07e0,
        blue: 0x001f,
    };
    assert_eq!(mask.pack(255, 0, 0), 0xf800);
    assert_eq!(mask.pack(0, 255, 0), 0x07e0);
    assert_eq!(mask.pack(0, 0, 255), 0x001f);
    assert!(mask.usable());
    assert!(
        !PixelFormat::Bitmask {
            red: 1,
            green: 1,
            blue: 2
        }
        .usable()
    );
}
