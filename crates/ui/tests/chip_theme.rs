use std::sync::Arc;

use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn render(r: &mut Renderer, p: &Painter) -> (u32, Vec<u8>) {
    r.render(p).unwrap();
    let (w, _, px) = r.read_rgba().unwrap();
    (w, px)
}

fn pixel(px: &(u32, Vec<u8>), x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * px.0 + x as u32) * 4) as usize;
    [px.1[i], px.1[i + 1], px.1[i + 2]]
}

fn close(a: [u8; 3], b: [u8; 3]) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= 3)
}

fn draw_chip(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> ((u32, Vec<u8>), f32) {
    let skin = Skin::new(theme);
    let mut p = Painter::new(w, h);
    let width = pill(r, &mut p, &skin, 20.0, 30.0, 44.0, "Live", true);
    (render(r, &p), width)
}

fn rounded(base: &Theme) -> Theme {
    let mut t = *base;
    t.chip.shape = ChipShape::Rounded;
    t.chip.radius = 6.0;
    t.chip.pad_ratio = 2.2;
    t
}

#[test]
fn a_themed_chip_is_rounded_and_wider_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = rounded(&base);
        for (w, h) in SIZES {
            let bg = render(&mut r, &Painter::new(w, h));
            let (px, sw) = draw_chip(&mut r, styled, w, h);
            let (pill_px, pw) = draw_chip(&mut r, base, w, h);
            assert!(sw > pw);
            let (x, y) = (20.0, 30.0);
            let fill = pixel(&px, x + 22.0, y + 22.0);
            assert!(!close(fill, pixel(&bg, x + 22.0, y + 22.0)));
            assert!(!close(pixel(&px, x + 1.0, y + 1.0), fill));
            assert!(close(pixel(&px, x + 4.0, y + 4.0), fill));
            assert!(close(
                pixel(&pill_px, x + 4.0, y + 4.0),
                pixel(&bg, x + 4.0, y + 4.0)
            ));
        }
    }
}

#[test]
fn the_default_chip_is_a_pill() {
    let t = Theme::cinema();
    assert_eq!(t.chip.shape, ChipShape::Pill);
    assert_eq!(t.chip.text_ratio, 0.55);
    assert_eq!(t.chip.pad_ratio, 1.1);
}
