#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Rect;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];
const SLOTS: HeaderBarSlots = HeaderBarSlots {
    leading_w: 44.0,
    trailing_w: 96.0,
};

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

#[test]
fn the_three_slots_sit_in_order_without_overlap_at_two_sizes() {
    for base in [Theme::cinema(), Theme::daylight()] {
        let m = base.header_bar_metrics();
        for (w, h) in SIZES {
            let l = header_bar_layout(&m, Rect::new(0.0, 0.0, w, h), SLOTS);
            assert_eq!(l.leading.w, SLOTS.leading_w);
            assert_eq!(l.trailing.w, SLOTS.trailing_w);
            assert!(l.leading.right() <= l.centre.x);
            assert!(l.centre.right() <= l.trailing.x);
            assert!((l.trailing.right() - (w - m.pad)).abs() < 0.01);
            assert_eq!(l.bar.h, m.height);
            assert!(l.centre.w > 0.0);
        }
    }
}

#[test]
fn the_centre_shrinks_but_never_goes_negative_in_a_tiny_bar() {
    let m = Theme::cinema().header_bar_metrics();
    let l = header_bar_layout(&m, Rect::new(0.0, 0.0, 100.0, 80.0), SLOTS);
    assert!(l.centre.w >= 0.0);
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (HeaderBarLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let l = header_bar_layout(
        &theme.header_bar_metrics(),
        Rect::new(0.0, 0.0, w, h),
        SLOTS,
    );
    let mut p = Painter::new(w, h);
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, theme.paper);
    header_bar(r, &mut p, &skin, &l, "Title");
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (l, rw, px)
}

#[test]
fn a_toml_fill_alpha_tints_the_bar_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, "[tokens.header_bar]\nfill_alpha = 0.8\n").unwrap();
        assert_eq!(styled.header_bar_metrics().fill_alpha, 0.8);
        for (w, h) in SIZES {
            let (l, bw, bpx) = draw(&mut r, base, w, h);
            let (_, sw, spx) = draw(&mut r, styled, w, h);
            let (x, y) = (l.leading.x + 2.0, l.bar.y + 2.0);
            assert_ne!(pixel(&bpx, bw, x, y), pixel(&spx, sw, x, y));
            assert_eq!(
                pixel(&bpx, bw, x, l.bar.bottom() + 8.0),
                pixel(&spx, sw, x, l.bar.bottom() + 8.0)
            );
        }
    }
}
