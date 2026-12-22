#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Rect;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn draw(
    r: &mut Renderer,
    theme: Theme,
    w: f32,
    h: f32,
    focus: f32,
) -> (SliderLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let layout = slider_layout(&theme.slider, Rect::new(20.0, 100.0, w - 40.0, 56.0));
    let state = SliderState::new(&theme, SliderSpec::new(0.0, 100.0, 10.0), 50.0);
    let mut p = Painter::new(w, h);
    slider(&mut p, &skin, &layout, &state, focus, "50");
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (layout, rw, px)
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

fn derived(base: &Theme) -> String {
    let eps = (base.slider.focus_epsilon + 0.9).min(1.0);
    format!("[tokens.slider]\nfocus_epsilon = {eps}\n")
}

#[test]
fn a_toml_slider_focus_epsilon_hides_the_ring_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        assert!((styled.slider.focus_epsilon - 0.92).abs() < 1e-5);
        for (w, h) in SIZES {
            let (l, bw, ring) = draw(&mut r, base, w, h, 0.5);
            let (_, _, hidden) = draw(&mut r, styled, w, h, 0.5);
            let (_, _, rest) = draw(&mut r, base, w, h, 0.0);
            let (cx, cy) = l.thumb_center(0.5);
            let at = (cx - l.ring_r + base.slider.ring_width * 0.5, cy);
            assert_ne!(pixel(&ring, bw, at.0, at.1), pixel(&hidden, bw, at.0, at.1));
            assert_eq!(pixel(&hidden, bw, at.0, at.1), pixel(&rest, bw, at.0, at.1));
        }
    }
}

#[test]
fn the_default_slider_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let s = t.slider;
        assert_eq!(s.focus_epsilon, 0.02);
        assert_eq!(
            (s.label_alpha, s.ink_alpha, s.thumb_shadow_dy),
            (0.9, 0.95, 2.0)
        );
    }
}
