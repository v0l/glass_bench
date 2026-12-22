#![cfg(feature = "toml")]

use glass_bench_core::Rect;
use glass_bench_core::dialog::Dialog;
use glass_bench_ui::*;

const STYLED: &str = r##"
[tokens.panel]
dialog_max_w = 400.0
dialog_chrome = 200.0
scrim_alpha = 0.9
glass_alpha = 0.5
title_alpha = 0.5
body_alpha = 0.5
button_label_alpha = 0.5
button_fill = 0.3
button_glow_share = 0.8
dialog_title_scale = 0.9
dialog_body_dy = 12.0
dialog_body_lines = 4.0
dialog_stack_gap = 30.0
dialog_stack_share = 0.8
dialog_stack_slack = 50.0
"##;

#[test]
fn every_new_dialog_token_loads_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    assert_eq!(t.panel.dialog_max_w, 400.0);
    assert_eq!(t.panel.dialog_chrome, 200.0);
    assert_eq!(t.panel.scrim_alpha, 0.9);
    assert_eq!(t.panel.button_glow_share, 0.8);
    assert_eq!(t.panel.dialog_body_lines, 4.0);
    assert_eq!(t.panel.dialog_stack_slack, 50.0);
}

#[test]
fn both_themes_default_to_the_old_dialog_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let p = t.panel;
        assert_eq!(
            [p.dialog_max_w, p.dialog_stack_share, p.dialog_stack_slack],
            [640.0, 0.9, 72.0]
        );
        assert_eq!(
            [p.dialog_title_scale, p.dialog_chrome, p.dialog_body_dy],
            [0.7, 120.0, 8.0]
        );
        assert_eq!([p.dialog_body_lines, p.dialog_stack_gap], [3.0, 20.0]);
        assert_eq!(
            [p.scrim_alpha, p.glass_alpha, p.title_alpha, p.body_alpha],
            [0.55, 0.3, 0.96, 0.8]
        );
        assert_eq!(
            [p.button_label_alpha, p.button_fill, p.button_glow_share],
            [0.95, 0.12, 0.4]
        );
    }
}

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 10.0
    }
}

#[test]
fn the_width_and_chrome_tokens_resize_the_dialog_at_phone_and_desktop_width() {
    for w in [390.0, 1280.0] {
        for base in [Theme::cinema(), Theme::daylight()] {
            let styled = Theme::from_toml(base, STYLED).unwrap();
            let d = Dialog::new("Title", "Body", &["OK", "Cancel"]);
            let area = Rect::new(0.0, 0.0, w, 844.0);
            let a = dialog_layout(&mut Fake, &Skin::new(base), &d, area);
            let b = dialog_layout(&mut Fake, &Skin::new(styled), &d, area);
            assert!(b.frame.outer.h > a.frame.outer.h);
            assert!(b.frame.outer.w <= a.frame.outer.w);
        }
    }
}
