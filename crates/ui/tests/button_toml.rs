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

fn derived(base: &Theme) -> String {
    let h = base.spacing.button_height * 0.75;
    format!(
        "[tokens.spacing]\nbutton_height = {h}\n[tokens.button]\nradius = 12.0\nfill = [0.9, 0.1, 0.1, 1.0]\nfill_alpha = 1.0\nring_alpha = 0.0\n"
    )
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> ((u32, Vec<u8>), f32) {
    let skin = Skin::new(theme);
    let mut p = Painter::new(w, h);
    let width = button(
        r,
        &mut p,
        &skin,
        "Go",
        20.0,
        30.0,
        0.0,
        None,
        false,
        skin.theme.accent,
    );
    assert!(width > 0.0);
    (render(r, &p), width)
}

fn blank(r: &mut Renderer, w: f32, h: f32) -> (u32, Vec<u8>) {
    render(r, &Painter::new(w, h))
}

#[test]
fn a_toml_button_sets_height_radius_and_fill_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        let h = base.spacing.button_height * 0.75;
        for (w, hh) in SIZES {
            let bg = blank(&mut r, w, hh);
            let (px, _) = draw(&mut r, styled, w, hh);
            let (x, y) = (20.0, 30.0);
            assert!(close(pixel(&px, x + 12.0, y + h * 0.5), [230, 26, 26]));
            assert!(close(pixel(&px, x + 12.0, y + h - 3.0), [230, 26, 26]));
            assert!(close(
                pixel(&px, x + 12.0, y + h + 4.0),
                pixel(&bg, x + 12.0, y + h + 4.0)
            ));
            assert!(close(pixel(&px, x + 5.0, y + 5.0), [230, 26, 26]));
            assert!(close(
                pixel(&px, x + 2.0, y + 2.0),
                pixel(&bg, x + 2.0, y + 2.0)
            ));
            let (pill, _) = draw(&mut r, base, w, hh);
            assert!(close(
                pixel(&pill, x + 5.0, y + 5.0),
                pixel(&bg, x + 5.0, y + 5.0)
            ));
        }
    }
}

#[test]
fn the_default_button_is_a_pill_with_a_paper_fill() {
    let t = Theme::cinema();
    assert_eq!(t.button.radius, f32::INFINITY);
    assert_eq!(t.button.fill, None);
    assert_eq!(t.button.fill_alpha, 0.12);
    assert_eq!(t.button.shadow_blur, 40.0);
    assert_eq!(t.button.text_gap, 4.0);
}
