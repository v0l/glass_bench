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

fn derived(base: &Theme) -> String {
    let c = base.paper;
    let width = base.avatar_metrics().ring_width * 2.0;
    let gap = base.avatar_metrics().gap * 3.0;
    format!(
        "[tokens.avatar]\nring_color = [{}, {}, {}]\nring_width = {width}\ngap = {gap}\n",
        c.r, c.g, c.b
    )
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (AvatarLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let area = Rect::new(0.0, 0.0, w, h);
    let layout = avatar_layout(&theme.avatar_metrics(), area, true);
    let mut p = Painter::new(w, h);
    let spec = AvatarSpec {
        image: None,
        ringed: true,
    };
    avatar(&mut p, &skin, &layout, &spec);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (layout, rw, px)
}

#[test]
fn a_toml_avatar_sets_ring_colour_width_and_gap_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        let (bm, sm) = (base.avatar_metrics(), styled.avatar_metrics());
        assert_eq!(sm.ring_width, bm.ring_width * 2.0);
        for (w, h) in SIZES {
            let (bl, bw, bpx) = draw(&mut r, base, w, h);
            let (sl, sw, spx) = draw(&mut r, styled, w, h);
            let cy = bl.outer.y + bl.outer.h * 0.5;
            let ring_x = bl.outer.x + bm.ring_width * 0.5;
            let want = |c: glass_bench_core::Color| {
                [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32)
            };
            let got = |px: &[u8], pw: u32, x: f32| pixel(px, pw, x, cy).map(|v| v as i32);
            for (g, c) in got(&bpx, bw, ring_x).iter().zip(want(bm.ring_color)) {
                assert!((g - c).abs() <= 3);
            }
            let styled_x = sl.outer.x + sm.ring_width * 0.5;
            for (g, c) in got(&spx, sw, styled_x).iter().zip(want(sm.ring_color)) {
                assert!((g - c).abs() <= 3);
            }
            let gap_x = bl.outer.x + bm.ring_width + bm.gap * 0.5;
            assert_ne!(pixel(&bpx, bw, gap_x, cy), pixel(&bpx, bw, ring_x, cy));
            assert!(sl.image.w < bl.image.w);
            assert_eq!(sl.image.w, sl.image.h);
        }
    }
}

#[test]
fn the_avatar_stays_square_and_inside_a_narrow_area() {
    let m = Theme::cinema().avatar_metrics();
    let area = Rect::new(10.0, 20.0, 40.0, 120.0);
    let l = avatar_layout(&m, area, true);
    assert_eq!(l.outer.w, 40.0);
    assert_eq!(l.outer.h, 40.0);
    assert_eq!(l.image.w, l.image.h);
    let want = 40.0 - 2.0 * (m.ring_width + m.gap);
    assert!((l.image.w - want).abs() < 0.01);
    assert!(l.image.x >= l.outer.x && l.image.right() <= l.outer.right());
    let bare = avatar_layout(&m, area, false);
    assert_eq!(bare.image, bare.outer);
    assert_eq!(bare.ring_width, 0.0);
}
