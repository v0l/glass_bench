#![cfg(feature = "toml")]

use glass_bench_ui::*;

const STYLED: &str = r##"
[tokens.toast]
height_pad_factor = 2.4
action_pad_factor = 2.0
wrap_slack = 1.3
glass_alpha = 0.6
text_alpha = 0.5
text_slack = 9.0
"##;

#[test]
fn every_new_toast_token_loads_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    assert_eq!(t.toast.height_pad_factor, 2.4);
    assert_eq!(t.toast.action_pad_factor, 2.0);
    assert_eq!(t.toast.wrap_slack, 1.3);
    assert_eq!(t.toast.glass_alpha, 0.6);
    assert_eq!(t.toast.text_alpha, 0.5);
    assert_eq!(t.toast.text_slack, 9.0);
}

#[test]
fn both_themes_default_to_the_old_toast_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(t.toast.height_pad_factor, 1.6);
        assert_eq!(t.toast.action_pad_factor, 1.5);
        assert_eq!(t.toast.wrap_slack, 1.1);
        assert_eq!(t.toast.glass_alpha, 0.35);
        assert_eq!(t.toast.text_alpha, 0.95);
        assert_eq!(t.toast.text_slack, 4.0);
    }
}

#[test]
fn the_height_factor_changes_toast_height() {
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, STYLED).unwrap();
        assert!(toast_height(&styled) > toast_height(&base));
    }
}
