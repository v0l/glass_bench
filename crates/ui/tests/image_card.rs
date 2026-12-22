use std::sync::Arc;

use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn pixel(px: &(u32, Vec<u8>), x: u32, y: u32) -> [u8; 3] {
    let i = ((y * px.0 + x) * 4) as usize;
    [px.1[i], px.1[i + 1], px.1[i + 2]]
}

fn byte(c: Color) -> [u8; 3] {
    [
        (c.r * 255.0).round() as u8,
        (c.g * 255.0).round() as u8,
        (c.b * 255.0).round() as u8,
    ]
}

fn near(a: [u8; 3], b: [u8; 3]) {
    for i in 0..3 {
        assert!(a[i].abs_diff(b[i]) <= 2, "{a:?} vs {b:?}");
    }
}

fn render(r: &mut Renderer, p: &Painter) -> (u32, Vec<u8>) {
    r.render(p).unwrap();
    let (w, _, px) = r.read_rgba().unwrap();
    (w, px)
}

#[test]
fn the_title_stays_inside_the_inset_at_phone_and_desktop_width() {
    let mut r = renderer();
    for theme in [Theme::cinema()] {
        let skin = Skin::new(theme);
        for w in [358.0, 648.0, 1232.0] {
            let card = Rect::new(16.0, 16.0, w, w * 0.56);
            let spec = ImageCardSpec {
                title: "A long featured title that has to wrap over two lines",
                meta: "12 viewers",
                image: None,
            };
            let l = image_card_layout(&mut r, &skin, card, &spec);
            let inner = card.inflate(-theme.image_card.inset);
            for part in [l.title, l.meta] {
                assert!(part.x >= inner.x - 0.01 && part.right() <= inner.right() + 0.01);
                assert!(part.y >= inner.y - 0.01 && part.bottom() <= inner.bottom() + 0.01);
            }
            assert!(l.meta.y >= l.title.bottom());
            assert!((l.meta.bottom() - inner.bottom()).abs() < 0.01);
            assert!(l.scrim.y >= card.y && l.scrim.bottom() == card.bottom());
            assert!(l.scrim.y <= l.title.y);
        }
    }
}

#[test]
fn the_title_size_follows_the_width_between_the_theme_bounds() {
    let skin = Skin::new(Theme::cinema());
    let (lo, hi) = skin.theme.image_card_title_range();
    assert_eq!(image_card_title_size(&skin, 100.0), lo);
    assert_eq!(image_card_title_size(&skin, 5000.0), hi);
    let mid = image_card_title_size(&skin, 648.0);
    assert!(mid > lo && mid < hi);
}

#[test]
fn the_scrim_darkens_the_bottom_and_leaves_the_top_of_the_image() {
    let mut r = renderer();
    let skin = Skin::new(Theme::cinema());
    let card = Rect::new(0.0, 0.0, 400.0, 224.0);
    let spec = ImageCardSpec {
        title: "T",
        meta: "",
        image: None,
    };
    let l = image_card_layout(&mut r, &skin, card, &spec);
    let mut p = Painter::new(400.0, 224.0);
    image_card(&mut p, &skin, &l, &spec);
    let px = render(&mut r, &p);
    let base = skin
        .theme
        .accent
        .mix(skin.theme.ink, skin.theme.image_card.placeholder_mix);
    near(pixel(&px, 380, 40), byte(base));
    let low = pixel(&px, 380, 222);
    assert!(low[0] < pixel(&px, 380, 40)[0] / 2, "{low:?}");
}

#[test]
fn the_accent_button_fills_with_the_accent_and_writes_the_on_accent_label() {
    let mut r = renderer();
    for theme in [Theme::cinema(), Theme::daylight()] {
        let skin = Skin::new(theme);
        let mut p = Painter::new(300.0, 160.0);
        p.fill(Rect::new(0.0, 0.0, 300.0, 160.0), 0.0, Color::BLACK);
        let rect = accent_button(&mut r, &mut p, &skin, "Watch stream", 20.0, 20.0, 0.0);
        let px = render(&mut r, &p);
        near(
            pixel(&px, rect.x as u32 + 3, rect.y as u32 + 20),
            byte(theme.accent),
        );
        let (x0, y0, x1, y1) = (
            rect.x as u32,
            rect.y as u32,
            rect.right() as u32,
            rect.bottom() as u32,
        );
        let label = byte(theme.on_accent);
        let mut found = false;
        for y in y0..y1 {
            for x in x0..x1 {
                let c = pixel(&px, x, y);
                if (0..3).all(|i| c[i].abs_diff(label[i]) <= 12) {
                    found = true;
                }
            }
        }
        assert!(found, "no label pixel in {}", theme.name);
    }
}

#[test]
fn an_app_restyles_the_accent_button_and_the_card_through_theme_fields() {
    let mut r = renderer();
    let mut theme = Theme::cinema();
    theme.accent = Color::new(1.0, 0.69, 0.0, 1.0);
    theme.on_accent = Color::new(0.05, 0.05, 0.06, 1.0);
    theme.spacing.button_height = 44.0;
    theme.radii.card = 12.0;
    theme.image_card.inset = 12.0;
    theme.image_card.title_min = Some(20.0);
    theme.image_card.title_max = Some(30.0);
    let skin = Skin::new(theme);
    let mut p = Painter::new(300.0, 100.0);
    let rect = accent_button(&mut r, &mut p, &skin, "Go", 10.0, 10.0, 0.0);
    assert_eq!(rect.h, 44.0);
    near(byte(theme.accent), [255, 176, 0]);
    assert_eq!(image_card_title_size(&skin, 5000.0), 30.0);
    let card = Rect::new(0.0, 0.0, 300.0, 160.0);
    let spec = ImageCardSpec {
        title: "T",
        meta: "m",
        image: None,
    };
    let l = image_card_layout(&mut r, &skin, card, &spec);
    assert!((l.meta.bottom() - (card.bottom() - 12.0)).abs() < 0.01);
}

#[test]
fn the_card_follows_the_theme_type_scale_and_radii() {
    let mut r = renderer();
    let spec = ImageCardSpec {
        title: "T",
        meta: "m",
        image: None,
    };
    let card = Rect::new(0.0, 0.0, 4000.0, 300.0);
    let base = Skin::new(Theme::cinema());
    let mut theme = Theme::cinema();
    theme.type_scale.display = 90.0;
    theme.type_scale.title = 40.0;
    theme.type_scale.caption = 31.0;
    theme.radii.card = 7.0;
    let changed = Skin::new(theme);
    assert_eq!(image_card_title_size(&changed, 4000.0), 90.0);
    assert_eq!(image_card_title_size(&changed, 10.0), 40.0);
    assert_ne!(
        image_card_title_size(&base, 4000.0),
        image_card_title_size(&changed, 4000.0)
    );
    let a = image_card_layout(&mut r, &base, card, &spec);
    let b = image_card_layout(&mut r, &changed, card, &spec);
    assert_eq!(b.radius, 7.0);
    assert_ne!(a.radius, b.radius);
    assert!(b.meta.h > a.meta.h);
    assert!(b.title.h > a.title.h);
}

#[test]
fn the_inset_and_gap_follow_the_frame_table() {
    let base = Theme::cinema();
    assert_eq!(base.image_card.inset, base.frame.pad.left);
    assert_eq!(base.image_card.gap, base.frame.gap);
    let wide = base.with_frame_override(
        Framed::ImageCard,
        FrameStyleOverride {
            pad: Some(Insets::all(33.0)),
            gap: Some(5.0),
            ..FrameStyleOverride::NONE
        },
    );
    assert_eq!(wide.image_card.inset, 33.0);
    assert_eq!(wide.image_card.gap, 5.0);
}

#[test]
fn every_theme_keeps_its_on_accent_text_readable_on_the_accent() {
    for theme in [Theme::cinema(), Theme::daylight()] {
        assert!(
            contrast_ratio(theme.on_accent, theme.accent) >= 3.0,
            "{}",
            theme.name
        );
    }
}
