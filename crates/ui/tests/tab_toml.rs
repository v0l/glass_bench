#![cfg(feature = "toml")]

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

fn blank(r: &mut Renderer, w: f32, h: f32) -> (u32, Vec<u8>) {
    render(r, &Painter::new(w, h))
}

fn draw_tabs(
    r: &mut Renderer,
    theme: Theme,
    w: f32,
    h: f32,
) -> ((u32, Vec<u8>), Vec<glass_bench_core::Rect>) {
    let skin = Skin::new(theme);
    let mut p = Painter::new(w, h);
    let anim = FocusAnim::default();
    let rects = tab_bar(
        r,
        &mut p,
        &skin,
        &["Home", "More"],
        &anim,
        None,
        20.0,
        30.0,
        0,
    );
    (render(r, &p), rects)
}

fn derived(base: &Theme) -> String {
    let pad = base.spacing.tab_pad * 0.5;
    format!("[tokens.spacing]\ntab_pad = {pad}\n[tokens.tab]\nradius = 8.0\nselected_fill = 1.0\n")
}

#[test]
fn a_toml_tab_sets_pad_radius_and_selected_fill_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        let paper = [
            (base.paper.r * 255.0).round() as u8,
            (base.paper.g * 255.0).round() as u8,
            (base.paper.b * 255.0).round() as u8,
        ];
        for (w, h) in SIZES {
            let bg = blank(&mut r, w, h);
            let (px, rects) = draw_tabs(&mut r, styled, w, h);
            let (_, plain) = draw_tabs(&mut r, base, w, h);
            let t = rects[0];
            let (x, y) = (t.x, t.y);
            assert!(close(pixel(&px, x + 12.0, y + t.h * 0.5), paper));
            assert!(close(
                pixel(&px, x + 1.0, y + 1.0),
                pixel(&bg, x + 1.0, y + 1.0)
            ));
            assert!(close(pixel(&px, x + 10.0, y + 10.0), paper));
            assert!((t.w - (plain[0].w - base.spacing.tab_pad)).abs() < 0.01);
            let (base_px, _) = draw_tabs(&mut r, base, w, h);
            assert!(!close(pixel(&base_px, x + 12.0, y + t.h * 0.5), paper));
        }
    }
}

#[test]
fn the_default_tab_is_a_pill() {
    let t = Theme::cinema();
    assert_eq!(t.tab.radius, f32::INFINITY);
    assert_eq!(t.tab.selected_fill, 0.14);
}
