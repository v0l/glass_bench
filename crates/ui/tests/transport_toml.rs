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
    let track = Rect::new(40.0, 200.0, w - 80.0, 10.0);
    let spec = SeekSpec {
        shown: 0.5,
        marks: &[],
        accent: theme.accent,
        focus: false,
    };
    let mut p = Painter::new(w, h);
    let knob = seek_bar(&mut p, &skin, track, &spec);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (knob, rw, px)
}

fn derived(base: &Theme) -> String {
    let knob = base.transport.knob_r * 2.0;
    let played = base.transport.played_alpha * 0.5;
    format!("[tokens.transport]\nknob_r = {knob}\nplayed_alpha = {played}\n")
}

#[test]
fn a_toml_transport_sets_knob_radius_and_played_alpha_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        assert_eq!(styled.transport.knob_r, base.transport.knob_r * 2.0);
        for (w, h) in SIZES {
            let (plain, bw, ppx) = draw(&mut r, base, w, h);
            let (wide, sw, spx) = draw(&mut r, styled, w, h);
            assert!((plain.w - base.transport.knob_r * 2.0).abs() < 0.01);
            assert!((wide.w - styled.transport.knob_r * 2.0).abs() < 0.01);
            let knob_cx = plain.x + plain.w * 0.5;
            let knob_cy = plain.y + plain.h * 0.5;
            assert_eq!(
                pixel(&ppx, bw, knob_cx, knob_cy),
                pixel(&spx, sw, knob_cx, knob_cy)
            );
            let edge = knob_cx + base.transport.knob_r + 3.0;
            assert_ne!(
                pixel(&ppx, bw, edge, knob_cy),
                pixel(&spx, sw, edge, knob_cy)
            );
            let track_y = 205.0;
            let x_played = 40.0 + (w - 80.0) * 0.25;
            let x_unplayed = 40.0 + (w - 80.0) * 0.75;
            let played_base = pixel(&ppx, bw, x_played, track_y);
            let played_styled = pixel(&spx, sw, x_played, track_y);
            let unplayed_base = pixel(&ppx, bw, x_unplayed, track_y);
            let unplayed_styled = pixel(&spx, sw, x_unplayed, track_y);
            assert_ne!(played_base, unplayed_base);
            assert_ne!(played_styled, played_base);
            assert_eq!(unplayed_base, unplayed_styled);
        }
    }
}

#[test]
fn the_default_transport_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let x = t.transport;
        assert_eq!(
            (x.knob_r, x.knob_r_focus, x.mark_edge, x.track_alpha),
            (12.0, 18.0, 0.002, 0.2)
        );
        assert_eq!(
            (x.played_alpha, x.mark_w, x.mark_lift, x.mark_alpha),
            (0.95, 4.0, 6.0, 0.9)
        );
        assert_eq!(
            (x.knob_glow_blur, x.knob_glow_alpha, x.bubble_radius),
            (36.0, 0.6, 20.0)
        );
        assert_eq!(
            (x.plate_pad, x.plate_radius, x.plate_epsilon),
            (18.0, 16.0, 0.01)
        );
    }
}
