#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Rect;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

fn tabs() -> Vec<Segment<'static>> {
    vec![
        Segment::new("Home").mark(Icon::Grid),
        Segment::new("Live").mark(Icon::Signal),
        Segment::new("Saved").mark(Icon::Like),
    ]
}

fn cfg() -> SegmentedConfig {
    SegmentedConfig {
        stacked: true,
        floating: true,
        width: SegmentWidth::Equal,
        ..Default::default()
    }
}

fn laid(r: &mut Renderer, s: &Skin, w: f32) -> SegmentedLayout {
    let m = measure_segments(r, s, &tabs(), &cfg());
    layout_segments(&s.theme.segmented, &m, Rect::new(0.0, 0.0, w, 0.0), &cfg())
}

#[test]
fn a_stacked_cell_is_taller_by_the_mark_and_its_gap() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let s = Skin::new(base);
        let t = &base.segmented;
        let l = laid(&mut r, &s, 360.0);
        assert_eq!(l.cell_h, t.height + t.mark_size + t.mark_gap);
        assert!(l.rects.iter().all(|c| c.h == l.cell_h));
        assert!(l.is_floating());
        assert!(l.rects.iter().all(|c| c.right() <= 360.0 + 0.01));
    }
}

#[test]
fn a_flat_bar_keeps_the_old_height() {
    let mut r = renderer();
    let s = Skin::new(Theme::cinema());
    let c = SegmentedConfig::default();
    let m = measure_segments(&mut r, &s, &tabs(), &c);
    let l = layout_segments(&s.theme.segmented, &m, Rect::new(0.0, 0.0, 600.0, 0.0), &c);
    assert_eq!(l.cell_h, s.theme.segmented.height);
    assert!(m.iter().all(|x| x.mark == 0.0));
}

#[test]
fn the_floating_bar_sits_at_the_bottom_centre_inside_the_inset() {
    let t = Theme::cinema().segmented;
    for (w, h) in SIZES {
        let container = Rect::new(0.0, 0.0, w, h);
        let bar = Rect::new(0.0, 0.0, 300.0, 90.0);
        let at = floating_bar(&t, container, bar);
        assert_eq!(at.w, 300.0);
        assert!((at.center().0 - w * 0.5).abs() < 0.01);
        assert!((at.bottom() - (h - t.float_inset)).abs() < 0.01);
    }
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (Rect, u32, Vec<u8>) {
    let s = Skin::new(theme);
    let l = laid(r, &s, w - 40.0);
    let at = floating_bar(
        &theme.segmented,
        Rect::new(0.0, 0.0, w, h),
        Rect::new(0.0, 0.0, l.track.w, l.track.h),
    );
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, theme.paper);
    p.push_translate(at.x, at.y);
    let st = SegmentedState::new(&theme, 3, 0);
    segmented_control(&mut p, &s, &tabs(), &l, &st);
    p.pop_transform();
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (at, rw, px)
}

#[test]
fn the_floating_shadow_darkens_the_pixel_below_the_bar_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let mut flat = base;
        flat.segmented.float_shadow_alpha = 0.0;
        for (w, h) in SIZES {
            let (at, bw, bpx) = draw(&mut r, base, w, h);
            let (_, fw, fpx) = draw(&mut r, flat, w, h);
            let (x, y) = (at.center().0, at.bottom() + 6.0);
            let (a, b) = (pixel(&bpx, bw, x, y), pixel(&fpx, fw, x, y));
            assert!(a.iter().map(|v| *v as u32).sum::<u32>() < b.iter().map(|v| *v as u32).sum());
        }
    }
}
