#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Scale;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 12.0
    }
}

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (BackPillLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let scale = Scale::fit(w, h, 1080.0, 1500.0);
    let layout = back_pill_layout(&mut Fake, &skin, &scale, 20.0, 30.0);
    let mut p = Painter::new(w, h);
    back_pill(&mut p, &skin, &layout, 0.0);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (layout, rw, px)
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

fn derived(base: &Theme) -> String {
    let ratio = base.back_pill.pad_ratio * 2.0;
    format!("[tokens.back_pill]\npad_ratio = {ratio}\nfill_alpha = 0.0\n")
}

#[test]
fn a_toml_back_pill_sets_padding_and_fill_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        for (w, h) in SIZES {
            let (plain, pw, ppx) = draw(&mut r, base, w, h);
            let (l, sw, spx) = draw(&mut r, styled, w, h);
            let grow = base.spacing.button_pad * 0.6 * 2.0;
            assert!((l.visual.w - plain.visual.w - grow).abs() < 0.01);
            let (x, y) = (
                l.visual.right() - l.visual.h * 0.5,
                l.visual.y + l.visual.h * 0.5,
            );
            let bg = {
                let blank = Painter::new(w, h);
                r.render(&blank).unwrap();
                let (bw, _, bpx) = r.read_rgba().unwrap();
                pixel(&bpx, bw, x, y)
            };
            let filled = pixel(&ppx, pw, plain.visual.right() - plain.visual.h * 0.5, y);
            assert_ne!(filled, bg);
            let unfilled = pixel(&spx, sw, x, y);
            assert_ne!(unfilled, filled);
        }
    }
}

#[test]
fn the_default_back_pill_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let b = t.back_pill;
        assert_eq!((b.pad_ratio, b.fill_alpha, b.focus_fill), (0.6, 0.55, 0.12));
        assert_eq!((b.glow_ratio, b.ink_alpha), (0.5, 0.95));
        assert_eq!(
            (b.chevron_arm, b.chevron_x, b.chevron_stroke),
            (0.28, 0.55, 0.12)
        );
        assert_eq!(
            (b.chevron_len, b.arm_rise, b.arm_h, b.arm_drop),
            (1.6, 0.9, 1.2, 0.3)
        );
    }
}
