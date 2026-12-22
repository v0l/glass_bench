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

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (Rect, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let rect = Rect::new(20.0, 100.0, w - 40.0, 120.0);
    let spec = EpgBlockSpec {
        title: "Show",
        time: "20:00 to 21:00",
        progress: Some(0.5),
        empty: false,
        focused: true,
        focus: 0.0,
        clip: Rect::new(0.0, 0.0, w, h),
    };
    let mut p = Painter::new(w, h);
    epg_block(&mut p, &skin, rect, &spec);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (rect, rw, px)
}

fn derived(base: &Theme) -> String {
    let pad = base.epg.block_pad * 2.0;
    let ring = base.epg.ring_focus * 0.5;
    format!("[tokens.epg]\nblock_pad = {pad}\nring_focus = {ring}\n")
}

#[test]
fn a_toml_epg_sets_block_pad_and_ring_alpha_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        assert_eq!(styled.epg.block_pad, base.epg.block_pad * 2.0);
        for (w, h) in SIZES {
            let (rect, bw, ppx) = draw(&mut r, base, w, h);
            let (_, sw, spx) = draw(&mut r, styled, w, h);
            let y = rect.bottom() - base.epg.bar_bottom + base.epg.bar_h * 0.5;
            let x = rect.x + base.epg.block_pad + 2.0;
            let base_bar = pixel(&ppx, bw, x, y);
            let styled_bar = pixel(&spx, sw, x, y);
            assert_ne!(base_bar, styled_bar);
            let out = pixel(&ppx, bw, x, rect.y + 1.0);
            assert_eq!(styled_bar, out);
            let edge_x = rect.x + 0.5;
            let edge_y = rect.y + rect.h * 0.5;
            assert_ne!(
                pixel(&ppx, bw, edge_x, edge_y),
                pixel(&spx, sw, edge_x, edge_y)
            );
        }
    }
}

#[test]
fn the_default_epg_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let e = t.epg;
        assert_eq!(
            (e.block_radius, e.block_pad, e.min_text_w, e.min_time_w),
            (14.0, 14.0, 70.0, 150.0)
        );
        assert_eq!((e.rest, e.rest_empty), (0.13, 0.05));
        assert_eq!((e.ring_focus, e.ring_rest, e.ring_width), (0.55, 0.1, 1.0));
        assert_eq!(
            (e.title_size, e.time_size, e.tick_label_size),
            (24.0, 19.0, 22.0)
        );
        assert_eq!(
            (e.logo_radius, e.logo_image_radius, e.logo_inset),
            (14.0, 8.0, 4.0)
        );
        assert_eq!((e.now_w, e.now_top, e.now_radius), (3.0, 2.0, 1.5));
    }
}
