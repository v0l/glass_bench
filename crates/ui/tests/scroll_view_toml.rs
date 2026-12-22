#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Rect;
use glass_bench_core::scroll::{Axis, ScrollSource};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let mut ctl = ScrollController::new(&theme, Axis::Vertical);
    ctl.set_extent(4000.0, h - 100.0);
    ctl.scroller_mut().scroll_by(ScrollSource::Wheel, 500.0);
    let area = Rect::new(10.0, 50.0, w - 20.0, h - 100.0);
    let mut p = Painter::new(w, h);
    scroll_view(
        &mut p,
        &skin,
        area,
        &ctl,
        ScrollViewStyle {
            bar: false,
            ..ScrollViewStyle::themed(&theme)
        },
        |_, _| {},
    );
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (rw, px)
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

#[test]
fn a_toml_scroll_view_sets_fade_height_and_edge_alpha_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let wide = base.scroll_view.fade * 4.0;
        let styled = Theme::from_toml(
            base,
            &format!("[tokens.scroll_view]\nfade = {wide}\nedge_alpha = 1.0\n"),
        )
        .unwrap();
        assert_eq!(ScrollViewStyle::themed(&styled).fade, wide);
        for (w, h) in SIZES {
            let (bw, plain) = draw(&mut r, base, w, h);
            let (_, deep) = draw(&mut r, styled, w, h);
            let inside_wide = 50.0 + base.scroll_view.fade * 2.0;
            let x = w * 0.5;
            assert_eq!(
                pixel(&plain, bw, x, inside_wide),
                pixel(&plain, bw, x, 20.0)
            );
            assert_ne!(pixel(&deep, bw, x, inside_wide), pixel(&deep, bw, x, 20.0));
            assert_ne!(pixel(&deep, bw, x, 51.0), pixel(&plain, bw, x, 51.0));
        }
    }
}

#[test]
fn the_default_scroll_view_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(t.scroll_view.fade, 28.0);
        assert_eq!(t.scroll_view.edge_alpha, 0.55);
        assert_eq!(ScrollViewStyle::themed(&t).fade, 28.0);
    }
}
