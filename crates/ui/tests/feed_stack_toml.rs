#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Rect;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::input::TextMeasure;
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

struct Mono;

impl TextMeasure for Mono {
    fn width(&mut self, text: &str, size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * size * 0.5
    }
}

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 4] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

fn layout(theme: &Theme, w: f32, h: f32) -> FeedLayout {
    FeedLayout::new(theme, Rect::new(20.0, h - 200.0, w - 40.0, 180.0), 2, 1.0)
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (FeedLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let l = layout(&theme, w, h);
    let spec = FeedRowSpec::new("A title that runs on", "body text here", 10.0)
        .image(FeedImage::Initial)
        .emphasis(true);
    let view = FeedRowView {
        id: 1,
        spec,
        slot: 0.0,
        alpha: 1.0,
        leaving: false,
    };
    let mut p = Painter::new(w, h);
    feed_stack(&mut p, &skin, &mut Mono, &[view], &l);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (l, rw, px)
}

fn derived(base: &Theme) -> String {
    let dark = base.feed_stack.glass_dark * 2.0;
    let fade = base.feed_stack.initial_fade * 0.5;
    format!("[tokens.feed_stack]\nglass_dark = {dark}\ninitial_fade = {fade}\n")
}

#[test]
fn a_toml_feed_stack_sets_glass_dark_and_initial_fade_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        assert_eq!(
            styled.feed_stack.glass_dark,
            base.feed_stack.glass_dark * 2.0
        );
        for (w, h) in SIZES {
            let (l, bw, ppx) = draw(&mut r, base, w, h);
            let (_, sw, spx) = draw(&mut r, styled, w, h);
            let row = l.row_rect(0.0);
            let panel = (row.x + row.w * 0.75, row.bottom() - l.pad * 0.5);
            let base_panel = pixel(&ppx, bw, panel.0, panel.1);
            let styled_panel = pixel(&spx, sw, panel.0, panel.1);
            assert_ne!(base_panel, styled_panel);
            let side = l.image_side();
            let initial = (row.x + l.pad + side * 0.5, row.y + l.pad + side * 0.12);
            assert_ne!(
                pixel(&ppx, bw, initial.0, initial.1),
                pixel(&spx, sw, initial.0, initial.1)
            );
        }
    }
}

#[test]
fn the_default_feed_stack_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let f = t.feed_stack;
        assert_eq!((f.retain_epsilon, f.alpha_epsilon), (0.002, 0.001));
        assert_eq!(
            (f.glass_dark, f.ring_ratio, f.initial_fade),
            (0.35, 0.2, 0.6)
        );
        assert_eq!((f.text_alpha, f.title_slack), (0.95, 4.0));
    }
}
