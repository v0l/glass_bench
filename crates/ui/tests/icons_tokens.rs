#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const STYLED: &str = r##"
[tokens.icons]
stroke = 5.0
"##;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn draw(r: &mut Renderer, theme: Theme, which: Icon, w: f32, h: f32) -> (u32, Vec<u8>) {
    let mut p = Painter::new(w, h);
    p.fill(
        Rect::new(0.0, 0.0, w, h),
        0.0,
        Color::new(0.0, 0.0, 0.0, 1.0),
    );
    let side = 160.0;
    icon_with(
        &mut p,
        Rect::new((w - side) * 0.5, (h - side) * 0.5, side, side),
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

fn lit(px: &(u32, Vec<u8>)) -> usize {
    px.1.as_chunks::<4>()
        .0
        .iter()
        .filter(|c| c[0] > 128)
        .count()
}

#[test]
fn every_new_icon_token_loads_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    assert_eq!(t.icons.stroke, 5.0);
}

#[test]
fn both_themes_default_to_the_old_icon_stroke() {
    for t in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(t.icons.stroke, 2.5);
    }
}

#[test]
fn the_stroke_token_changes_icon_pixels_at_phone_and_desktop_size() {
    let mut r = renderer();
    for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
        for base in [Theme::cinema(), Theme::daylight()] {
            let styled = Theme::from_toml(base, STYLED).unwrap();
            let plain = draw(&mut r, base, Icon::Info, w, h);
            assert_eq!(plain, draw(&mut r, base, Icon::Info, w, h));
            let thick = draw(&mut r, styled, Icon::Info, w, h);
            assert_ne!(plain.1, thick.1);
            assert!(
                lit(&thick) > lit(&plain),
                "{w}x{h} {}: {} <= {}",
                base.name,
                lit(&thick),
                lit(&plain)
            );
        }
    }
}

#[test]
fn the_stroke_token_reaches_every_stroked_icon() {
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
    let styled = Theme::from_toml(base, STYLED).unwrap();
    for which in stroked {
        let plain = draw(&mut r, base, which, 390.0, 844.0);
        let thick = draw(&mut r, styled, which, 390.0, 844.0);
        assert!(
            lit(&thick) > lit(&plain),
            "{which:?}: {} <= {}",
            lit(&thick),
            lit(&plain)
        );
    }
}

#[test]
fn the_default_theme_icon_stroke_is_the_token() {
    let mut r = renderer();
    let base = Theme::cinema();
    let painted = with_default_theme(base, || {
        let mut p = Painter::new(390.0, 844.0);
        p.fill(
            Rect::new(0.0, 0.0, 390.0, 844.0),
            0.0,
            Color::new(0.0, 0.0, 0.0, 1.0),
        );
        icon(
            &mut p,
            Rect::new(115.0, 342.0, 160.0, 160.0),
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
}
