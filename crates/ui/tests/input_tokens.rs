#![cfg(feature = "toml")]

use glass_bench_core::Rect;
use glass_bench_ui::*;

const STYLED: &str = r##"
[tokens.text_input]
selection_radius = 7.0
text_alpha = 0.5
slice_slack = 9.0
caret_min_fade = 0.2
radius = 10.0
min_height = 80.0
"##;

#[test]
fn every_new_input_token_loads_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    assert_eq!(t.text_input.selection_radius, 7.0);
    assert_eq!(t.text_input.text_alpha, 0.5);
    assert_eq!(t.text_input.slice_slack, 9.0);
    assert_eq!(t.text_input.caret_min_fade, 0.2);
}

#[test]
fn both_themes_default_to_the_old_input_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(t.text_input.selection_radius, 3.0);
        assert_eq!(t.text_input.text_alpha, 0.95);
        assert_eq!(t.text_input.slice_slack, 4.0);
        assert_eq!(t.text_input.caret_min_fade, 0.6);
    }
}

#[test]
fn a_theme_file_changes_input_height_at_phone_and_desktop_width() {
    for w in [358.0, 1232.0] {
        for base in [Theme::cinema(), Theme::daylight()] {
            let styled = Theme::from_toml(base, STYLED).unwrap();
            let area = Rect::new(10.0, 10.0, w, 48.0);
            let a = text_input_layout(&base, area);
            let b = text_input_layout(&styled, area);
            assert!(b.bounds.h > a.bounds.h);
        }
    }
}
