#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Rect;
use glass_bench_core::keyboard::Keyboard;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * size * 0.5
    }
}

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (KeyboardLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let kb = Keyboard::qwerty(false, "Next");
    let area = Rect::new(0.0, 0.0, w, h * 0.5);
    let layout = keyboard_layout_themed(&kb, &theme.keyboard, area, 96.0, 28.0);
    let mut p = Painter::new(w, h);
    keyboard(&mut p, &skin, &mut Fake, &kb, &layout, None);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (layout, rw, px)
}

fn derived(base: &Theme) -> String {
    let rest = base.keyboard.rest_alpha * 2.0;
    let ratio = base.keyboard.radius_ratio;
    format!("[tokens.keyboard]\nrest_alpha = {rest}\nradius_ratio = {ratio}\n")
}

#[test]
fn a_toml_keyboard_sets_rest_alpha_and_radius_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        assert_eq!(styled.keyboard.rest_alpha, base.keyboard.rest_alpha * 2.0);
        for (w, h) in SIZES {
            let (plain, bw, ppx) = draw(&mut r, base, w, h);
            let (_, sw, spx) = draw(&mut r, styled, w, h);
            let key = &plain.keys[0].rect;
            let at = (key.x + key.w * 0.5, key.y + key.h * 0.5);
            assert_ne!(pixel(&ppx, bw, at.0, at.1), pixel(&spx, sw, at.0, at.1));
            let r = base.keyboard.radius_ratio * key.h;
            let corner = (key.x + r * 0.35, key.y + r * 0.35);
            assert_ne!(
                pixel(&ppx, bw, corner.0, corner.1),
                pixel(&spx, sw, corner.0, corner.1)
            );
        }
    }
}

#[test]
fn the_default_keyboard_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let k = t.keyboard;
        assert_eq!(
            (k.label_ratio, k.rest_alpha, k.tone_alpha),
            (0.42, 0.09, 0.24)
        );
        assert_eq!(
            (k.radius_ratio, k.glow_ratio, k.ink_alpha),
            (0.28, 0.3, 0.95)
        );
        assert_eq!((k.unit_ratio, k.width_epsilon), (1.25, 0.001));
    }
}
