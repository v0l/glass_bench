#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];
const SIDE: f32 = 160.0;
const RING_RADIUS: f32 = 15.0;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn doubled(base: Theme) -> Theme {
    let stroke = base.icons.stroke * 2.0;
    Theme::from_toml(base, &format!("[tokens.icons]\nstroke = {stroke}\n")).unwrap()
}

fn draw(r: &mut Renderer, theme: Theme, which: Icon, w: f32, h: f32) -> (u32, Vec<u8>) {
    let mut p = Painter::new(w, h);
    p.fill(
        Rect::new(0.0, 0.0, w, h),
        0.0,
        Color::new(0.0, 0.0, 0.0, 1.0),
    );
    icon_with(
        &mut p,
        Rect::new((w - SIDE) * 0.5, (h - SIDE) * 0.5, SIDE, SIDE),
        which,
        "",
        700,
        Color::WHITE,
        &theme.icons,
    );
    r.render(&p).unwrap();
    let (pw, _, px) = r.read_rgba().unwrap();
    (pw, px)
}

fn pixel(px: &(u32, Vec<u8>), x: i32, y: i32) -> [u8; 4] {
    let i = ((y as u32 * px.0 + x as u32) * 4) as usize;
    [px.1[i], px.1[i + 1], px.1[i + 2], px.1[i + 3]]
}

fn centre(w: f32, h: f32) -> (i32, i32) {
    ((w * 0.5) as i32, (h * 0.5) as i32)
}

#[test]
fn every_new_icon_token_loads_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), "[tokens.icons]\nstroke = 5.0\n").unwrap();
    assert_eq!(t.icons.stroke, 5.0);
}

#[test]
fn both_themes_default_to_the_old_icon_stroke() {
    for t in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(t.icons.stroke, 2.5);
    }
}

#[test]
fn the_stroke_token_sets_the_ring_edge_at_phone_and_desktop_size() {
    let mut r = renderer();
    for (w, h) in SIZES {
        let (cx, cy) = centre(w, h);
        for base in [Theme::cinema(), Theme::daylight()] {
            let s = base.icons.stroke;
            let edge = cx - (RING_RADIUS - s * 0.5) as i32;
            let hollow = cx - (RING_RADIUS - s * 1.5) as i32;
            let styled = doubled(base);
            assert_eq!(styled.icons.stroke, s * 2.0);
            let plain = draw(&mut r, base, Icon::Info, w, h);
            let thick = draw(&mut r, styled, Icon::Info, w, h);
            assert_eq!(plain, draw(&mut r, base, Icon::Info, w, h));
            let ink = pixel(&plain, edge, cy);
            assert!(
                ink[0] > 100 && ink[1] > 100 && ink[2] > 100,
                "{w}x{h} {}: edge at ({edge}, {cy}) is {ink:?}",
                base.name
            );
            let clear = pixel(&plain, hollow, cy);
            assert!(
                clear[0] < 40 && clear[1] < 40 && clear[2] < 40,
                "{w}x{h} {}: inside at ({hollow}, {cy}) is {clear:?}",
                base.name
            );
            let filled = pixel(&thick, hollow, cy);
            assert!(
                filled[0] > 200 && filled[1] > 200 && filled[2] > 200,
                "{w}x{h} {}: doubled stroke at ({hollow}, {cy}) is {filled:?}",
                base.name
            );
        }
    }
}

#[test]
fn the_doubled_stroke_adds_ink_to_every_stroked_icon() {
    let mut r = renderer();
    let stroked = [
        Icon::Volume,
        Icon::Captions,
        Icon::Fit,
        Icon::Info,
        Icon::External,
        Icon::Signal,
        Icon::PlayCircle,
        Icon::Film,
        Icon::Grid,
    ];
    let base = Theme::cinema();
    let styled = doubled(base);
    for which in stroked {
        let plain = draw(&mut r, base, which, 390.0, 844.0);
        let thick = draw(&mut r, styled, which, 390.0, 844.0);
        let lit = |px: &(u32, Vec<u8>)| {
            px.1.as_chunks::<4>()
                .0
                .iter()
                .filter(|c| c[0] > 128)
                .count()
        };
        assert!(
            lit(&thick) > lit(&plain),
            "{which:?}: {} <= {}",
            lit(&thick),
            lit(&plain)
        );
    }
}

#[test]
fn the_default_theme_feeds_the_stroke_to_icon() {
    let mut r = renderer();
    let base = Theme::cinema();
    let (cx, cy) = centre(390.0, 844.0);
    let edge = cx - (RING_RADIUS - base.icons.stroke * 0.5) as i32;
    let painted = with_default_theme(base, || {
        let mut p = Painter::new(390.0, 844.0);
        p.fill(
            Rect::new(0.0, 0.0, 390.0, 844.0),
            0.0,
            Color::new(0.0, 0.0, 0.0, 1.0),
        );
        icon(
            &mut p,
            Rect::new((390.0 - SIDE) * 0.5, (844.0 - SIDE) * 0.5, SIDE, SIDE),
            Icon::Info,
            "",
            700,
            Color::WHITE,
        );
        p
    });
    r.render(&painted).unwrap();
    let (_, _, px) = r.read_rgba().unwrap();
    let direct = draw(&mut r, base, Icon::Info, 390.0, 844.0);
    assert_eq!(px, direct.1);
    let ink = pixel(&(390, px), edge, cy);
    assert!(ink[0] > 100, "{ink:?}");
}
