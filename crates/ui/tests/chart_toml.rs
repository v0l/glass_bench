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

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (ChartLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let values = [4.0, 9.0, 6.0, 12.0];
    let labels = ["a", "b", "c", "d"];
    let data = ChartData::new(&values, &labels);
    let area = Rect::new(20.0, 80.0, w - 40.0, 300.0);
    let layout = chart_layout(&theme, ChartKind::Line, &data, area);
    let mut p = Painter::new(w, h);
    line_chart(&mut p, &skin, &layout, &data, Some(1), 0.5);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (layout, rw, px)
}

fn derived(base: &Theme) -> String {
    let char_w = base.chart.char_w * 2.0;
    let epsilon = (base.chart.focus_epsilon + 0.5).min(1.0);
    format!("[tokens.chart]\nchar_w = {char_w}\nfocus_epsilon = {epsilon}\n")
}

#[test]
fn a_toml_chart_sets_gutter_and_focus_epsilon_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        assert_eq!(styled.chart.char_w, base.chart.char_w * 2.0);
        for (w, h) in SIZES {
            let (plain, bw, ppx) = draw(&mut r, base, w, h);
            let (wide, sw, spx) = draw(&mut r, styled, w, h);
            assert!(wide.plot.x > plain.plot.x + 1.0);
            let (gx, _) = plain.points[1];
            let probe_y = plain.plot.y + 3.0;
            let guide = pixel(&ppx, bw, gx, probe_y);
            let styled_guide = pixel(&spx, sw, gx, probe_y);
            let blank = pixel(&ppx, bw, w - 1.0, h - 1.0);
            assert_ne!(guide, blank);
            assert_eq!(styled_guide, blank);
        }
    }
}

#[test]
fn the_default_chart_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let c = t.chart;
        assert_eq!(
            (c.char_w, c.readout_alpha, c.focus_epsilon),
            (0.68, 0.95, 0.02)
        );
    }
}
