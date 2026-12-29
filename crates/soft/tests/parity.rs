mod common;

use common::*;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::Painter;
use glass_bench_paint::Quality;
use glass_bench_paint::TextMeasurer;
use glass_bench_paint::TextStyle;
use glass_bench_soft::Soft;

const SHAPES_MAX_LEVELS: u32 = 2;
const SHAPES_MEAN: f64 = 0.05;
const WIDGETS_MEAN: f64 = 0.75;

#[test]
fn a_label_that_fits_its_box_is_not_truncated() {
    let mut soft = Soft::new(W, H, Quality::Low, fonts());
    for text in [
        "Library",
        "Settings",
        "Someone",
        "12 items",
        "Two words here",
    ] {
        let style = TextStyle::new(16.0, 400, Color::WHITE);
        let natural = soft.measure_text(text, &style).width;
        for spare in [0.0, 1.0] {
            let m = soft.measure_text(text, &style.width(natural + spare).lines(1));
            assert!(!m.truncated, "{text:?} spare {spare}");
        }
        let narrow = style.width(natural * 0.7).lines(1);
        assert!(soft.measure_text(text, &narrow).truncated);
    }
}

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

const STOPS: [u32; 3] = [0xed4264, 0xf5928d, 0xffedbc];
const SEAM_LEVELS: u8 = 3;

fn stops_scene(rect: Rect, radius: f32, angle: f32, alpha: f32) -> Painter {
    let mut p = Painter::new(W as f32, H as f32);
    p.fill(
        Rect::new(0.0, 0.0, W as f32, H as f32),
        0.0,
        Color::hex(0x101820),
    );
    p.push_alpha(alpha);
    p.gradient_stops(rect, radius, STOPS.map(Color::hex), angle);
    p.pop_alpha();
    p
}

fn line_across(px: &[u8], rect: Rect, angle: f32) -> Vec<[u8; 3]> {
    let across = angle % 180.0 != 0.0;
    let (from, len) = if across {
        (rect.x, rect.w)
    } else {
        (rect.y, rect.h)
    };
    let (first, last) = (from.ceil() as usize + 1, (from + len).floor() as usize - 1);
    let mid_x = (rect.x + rect.w * 0.5) as usize;
    let mid_y = (rect.y + rect.h * 0.5) as usize;
    (first..last)
        .map(|i| {
            let (x, y) = if across { (i, mid_y) } else { (mid_x, i) };
            let at = (y * W + x) * 4;
            [px[at], px[at + 1], px[at + 2]]
        })
        .collect()
}

fn step(a: &[u8; 3], b: &[u8; 3]) -> u8 {
    (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap()
}

#[test]
fn a_gradient_rim_and_an_inner_shadow_are_lit_from_the_top_on_both_backends() {
    let mut r = wgpu_renderer(Some(1));
    r.quality = Quality::High;
    let mut soft = Soft::new(W, H, Quality::High, fonts());
    let body = Rect::new(40.0, 40.0, 160.0, 100.0);
    let mut p = Painter::new(W as f32, H as f32);
    p.fill(
        Rect::new(0.0, 0.0, W as f32, H as f32),
        0.0,
        Color::hex(0x404040),
    );
    p.inner_shadow(body, 20.0, 10.0, Color::BLACK.alpha(0.6), (0.0, 4.0), 0.0);
    let white = Color::WHITE;
    p.gradient_ring(body, 20.0, 2.0, white.alpha(0.8), white.alpha(0.1), 180.0);
    let gpu = wgpu_pixels(&mut r, &p);
    let cpu = soft_pixels(&mut soft, &p);
    assert!(
        max_abs(&gpu, &cpu) <= SHAPES_MAX_LEVELS,
        "{}",
        max_abs(&gpu, &cpu)
    );
    for px in [&gpu, &cpu] {
        let at = |x: usize, y: usize| px[(y * W + x) * 4];
        assert!(at(120, 40) > at(120, 139) + 60, "rim is brighter on top");
        assert!(at(120, 44) + 10 < at(120, 90), "top inner edge is shaded");
        assert!(at(120, 44) < at(120, 135), "shadow falls from the top");
        assert_eq!(at(120, 30), 0x40, "nothing outside the body");
        assert_eq!(at(42, 42), 0x40, "nothing outside the corner");
    }
}

#[test]
fn a_three_stop_gradient_has_no_seam_at_the_middle_stop() {
    let mut r = wgpu_renderer(Some(1));
    let mut soft = Soft::new(W, H, Quality::Low, fonts());
    let rects = [
        Rect::new(20.0, 20.0, 200.0, 200.0),
        Rect::new(20.0, 20.0, 201.0, 201.0),
        Rect::new(20.25, 20.25, 200.5, 200.5),
    ];
    let mut seams = Vec::new();
    for rect in rects {
        for radius in [0.0, 12.0] {
            for angle in [90.0, 180.0, 270.0, 0.0] {
                for alpha in [1.0, 0.6] {
                    let p = stops_scene(rect, radius, angle, alpha);
                    let gpu = wgpu_pixels(&mut r, &p);
                    let cpu = soft_pixels(&mut soft, &p);
                    for (backend, px) in [("wgpu", &gpu), ("soft", &cpu)] {
                        let line = line_across(px, rect, angle);
                        let worst = line.windows(2).map(|w| step(&w[0], &w[1])).max().unwrap();
                        if worst > SEAM_LEVELS {
                            seams.push(format!(
                                "{backend} {rect:?} r{radius} a{angle} x{alpha}: {worst}"
                            ));
                        }
                    }
                    assert!(
                        max_abs(&gpu, &cpu) <= SHAPES_MAX_LEVELS,
                        "{rect:?} r{radius} a{angle} x{alpha}: {}",
                        max_abs(&gpu, &cpu)
                    );
                }
            }
        }
    }
    assert!(seams.is_empty(), "{}", seams.join("\n"));
}

#[test]
fn a_three_stop_gradient_runs_first_to_last_along_its_angle() {
    let mut r = wgpu_renderer(Some(1));
    let mut soft = Soft::new(W, H, Quality::Low, fonts());
    let rect = Rect::new(20.0, 20.0, 201.0, 201.0);
    let want = STOPS.map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]);
    for (angle, flip) in [(90.0, false), (180.0, false), (270.0, true), (0.0, true)] {
        let p = stops_scene(rect, 0.0, angle, 1.0);
        let gpu = wgpu_pixels(&mut r, &p);
        let cpu = soft_pixels(&mut soft, &p);
        for px in [&gpu, &cpu] {
            let mut line = line_across(px, rect, angle);
            if flip {
                line.reverse();
            }
            let ends = [line[0], line[line.len() / 2], line[line.len() - 1]];
            for (got, want) in ends.iter().zip(&want) {
                assert!(step(got, want) <= SEAM_LEVELS, "{angle}: {got:?} {want:?}");
            }
        }
    }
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
fn soft_tabular_digits_measure_and_draw_one_width() {
    let mut r = wgpu_renderer(Some(1));
    let mut soft = Soft::new(W, H, Quality::Low, fonts());
    for weight in [400, 500, 700] {
        let st = TextStyle::new(40.0, weight, Color::WHITE).tabular();
        let one = soft.measure_text("0", &st).width;
        for d in '0'..='9' {
            let text: String = [d; 4].iter().collect();
            let width = soft.measure_text(&text, &st).width;
            assert!((width - one * 4.0).abs() < 0.01, "{weight} {text} {width}");
            let wgpu = TextMeasurer::measure_text(&mut r, &text, &st).width;
            assert!(
                (width - wgpu).abs() <= 1.0,
                "{weight} {text} {width} {wgpu}"
            );
        }
        let ends: Vec<usize> = ["1111|", "0000|"]
            .iter()
            .map(|text| {
                let mut p = Painter::new(W as f32, H as f32);
                p.text(10.0, 10.0, text, st);
                let mut s = Soft::new(W, H, Quality::Low, fonts());
                s.render(&p);
                s.rgba()
                    .chunks(4)
                    .enumerate()
                    .filter(|(_, px)| px[0] > 128)
                    .map(|(i, _)| i % W)
                    .max()
                    .unwrap()
            })
            .collect();
        assert_eq!(ends[0], ends[1], "{weight}");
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
