use std::sync::Arc;

use glass_bench_core::{Color, Rect};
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

fn near(a: [u8; 3], c: Color) -> bool {
    [c.r, c.g, c.b]
        .iter()
        .zip(a)
        .all(|(want, got)| (want * 255.0 - got as f32).abs() <= 3.0)
}

fn washed_panel(base: Theme) -> Theme {
    let mut t = base;
    t.panel.wash_from = base.accent;
    t.panel.wash_to = base.accent;
    t.panel.wash_angle = 90.0;
    t.panel.wash_alpha = 1.0;
    t
}

fn washed_card(base: Theme) -> Theme {
    let mut t = base;
    t.card.wash_from = base.accent;
    t.card.wash_to = base.accent;
    t.card.wash_angle = 90.0;
    t.card.wash_alpha = 1.0;
    t
}

fn draw_panel(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (PanelFrame, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let area = Rect::new(0.0, 0.0, w, h);
    let frame = panel_frame_with(&theme.panel, area, w, h, 0.0);
    let mut p = Painter::new(w, h);
    panel(&mut p, &skin, &frame, None);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (frame, rw, px)
}

fn draw_card(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (Rect, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let rect = Rect::new(10.0, 10.0, w - 20.0, h - 20.0);
    let art = CardArt {
        title: "",
        from: Color::new(0.9, 0.1, 0.1, 1.0),
        to: Color::new(0.1, 0.1, 0.9, 1.0),
        image: None,
        progress: None,
        tag: None,
        tag_fill: None,
        note: None,
    };
    let mut p = Painter::new(w, h);
    let mut look = CardLook::new(&skin, 0.0);
    look.dim = 0.0;
    card(r, &mut p, &skin, rect, &art, &look, 0.0, &mut |_, _| {});
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (rect, rw, px)
}

#[test]
fn both_themes_default_to_no_wash() {
    for t in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(t.panel.wash_alpha, 0.0);
        assert_eq!(t.card.wash_alpha, 0.0);
        assert_eq!(t.panel.wash_angle, 160.0);
        assert_eq!(t.card.wash_angle, 160.0);
    }
}

#[test]
fn a_themed_panel_wash_covers_the_panel_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = washed_panel(base);
        assert_eq!(styled.panel.wash_alpha, 1.0);
        for (w, h) in SIZES {
            let (f, bw, bpx) = draw_panel(&mut r, base, w, h);
            let (_, sw, spx) = draw_panel(&mut r, styled, w, h);
            let at = (f.outer.x + f.outer.w * 0.5, f.outer.y + f.outer.h * 0.5);
            assert!(!near(pixel(&bpx, bw, at.0, at.1), base.accent));
            assert!(near(pixel(&spx, sw, at.0, at.1), base.accent));
        }
    }
}

#[test]
fn a_themed_card_wash_covers_the_card_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = washed_card(base);
        assert_eq!(styled.card.wash_alpha, 1.0);
        for (w, h) in SIZES {
            let (rect, bw, bpx) = draw_card(&mut r, base, w, h);
            let (_, sw, spx) = draw_card(&mut r, styled, w, h);
            let at = (rect.x + rect.w * 0.5, rect.y + rect.h * 0.4);
            assert!(!near(pixel(&bpx, bw, at.0, at.1), base.accent));
            assert!(near(pixel(&spx, sw, at.0, at.1), base.accent));
        }
    }
}
