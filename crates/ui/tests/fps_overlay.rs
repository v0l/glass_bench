use glass_bench_core::Rect;
use glass_bench_core::frame_clock::FrameClock;
use glass_bench_paint::Item;
use glass_bench_render::Painter;
use glass_bench_ui::*;

const SCREENS: [(f32, f32); 4] = [
    (1280.0, 720.0),
    (1920.0, 1080.0),
    (390.0, 844.0),
    (412.0, 900.0),
];

fn clock() -> FrameClock {
    let mut c = FrameClock::new();
    for _ in 0..20 {
        c.frame(1.0 / 60.0);
    }
    c
}

#[test]
fn the_plate_sits_inside_the_top_right_corner_on_every_screen() {
    for theme in [Theme::cinema(), Theme::daylight()] {
        let skin = Skin::new(theme);
        for (w, h) in SCREENS {
            let screen = Rect::new(0.0, 0.0, w, h);
            let r = fps_overlay_rect(&skin, screen);
            assert!(r.x >= 0.0 && r.y >= 0.0, "{w}x{h}");
            assert!(r.x + r.w <= w && r.y + r.h <= h, "{w}x{h}");
            assert!(r.x > w * 0.5 && r.y < h * 0.25, "{w}x{h}");
        }
    }
}

#[test]
fn the_overlay_adds_its_items_after_everything_already_drawn() {
    let skin = Skin::new(Theme::cinema());
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(Rect::new(0.0, 0.0, 1280.0, 720.0), 0.0, skin.theme.ink);
    let before = p.items.len();
    fps_overlay(
        &mut p,
        &skin,
        Rect::new(0.0, 0.0, 1280.0, 720.0),
        clock().stats(),
    );
    assert!(p.items.len() > before);
    let texts: Vec<String> = p.items[before..]
        .iter()
        .filter_map(|i| match i {
            Item::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["60 fps".to_string(), "16.7 ms".to_string()]);
}

#[test]
fn no_frames_yet_shows_placeholders() {
    let skin = Skin::new(Theme::cinema());
    let mut p = Painter::new(800.0, 600.0);
    fps_overlay(&mut p, &skin, Rect::new(0.0, 0.0, 800.0, 600.0), None);
    let texts: Vec<String> = p
        .items
        .iter()
        .filter_map(|i| match i {
            Item::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, vec!["- fps".to_string(), "- ms".to_string()]);
}
