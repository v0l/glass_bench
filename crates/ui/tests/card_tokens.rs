#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const STYLED: &str = r##"
[tokens.card]
art_angle = 90.0
art_tint_mix = 0.6
fade_angle = 0.0
chip_text_slack = 9.0
hero_title_grow = 10.0
hero_inset_extra = 12.0
"##;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> Vec<u8> {
    let skin = Skin::new(theme);
    let mut p = Painter::new(w, h);
    let rect = Rect::new(10.0, 10.0, w - 20.0, h - 20.0);
    let art = CardArt {
        title: "Title",
        from: Color::new(0.9, 0.1, 0.1, 1.0),
        to: Color::new(0.1, 0.1, 0.9, 1.0),
        image: None,
        progress: Some(0.5),
        tag: Some("tag"),
        tag_fill: None,
        note: None,
    };
    let look = CardLook::new(&skin, 0.0);
    card(r, &mut p, &skin, rect, &art, &look, 0.0, &mut |_, _| {});
    r.render(&p).unwrap();
    r.read_rgba().unwrap().2
}

#[test]
fn every_new_card_token_loads_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    assert_eq!(t.card.art_angle, 90.0);
    assert_eq!(t.card.art_tint_mix, 0.6);
    assert_eq!(t.card.fade_angle, 0.0);
    assert_eq!(t.card.chip_text_slack, 9.0);
    assert_eq!(t.card.hero_title_grow, 10.0);
    assert_eq!(t.card.hero_inset_extra, 12.0);
}

#[test]
fn both_themes_default_to_the_old_card_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(t.card.art_angle, 160.0);
        assert_eq!(t.card.fade_angle, 180.0);
        assert_eq!(t.card.art_tint_mix, 0.35);
        assert_eq!(t.card.chip_text_slack, 4.0);
        assert_eq!(t.card.hero_title_grow, 6.0);
        assert_eq!(t.card.hero_inset_extra, 6.0);
    }
}

#[test]
fn the_gradient_angle_token_changes_pixels_at_phone_and_desktop_size() {
    let mut r = renderer();
    for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
        for base in [Theme::cinema(), Theme::daylight()] {
            let same = draw(&mut r, base, w, h);
            assert_eq!(same, draw(&mut r, base, w, h));
            let styled = Theme::from_toml(base, STYLED).unwrap();
            assert_ne!(same, draw(&mut r, styled, w, h));
        }
    }
}
