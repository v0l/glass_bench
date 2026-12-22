#![cfg(feature = "toml")]

use glass_bench_ui::*;

const STYLED: &str = r##"
[tokens.settings]
text_share = 0.5
title_grow = 1.5
title_alpha = 0.5
label_selected_alpha = 0.6
label_alpha = 0.3
label_width_share = 0.4
toggle_w_ratio = 1.4
toggle_on_alpha = 0.5
toggle_off_alpha = 0.4
knob_inset = 5.0
knob_off_alpha = 0.6
"##;

#[test]
fn every_new_settings_token_loads_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    let s = t.settings;
    assert_eq!([s.text_share, s.title_grow, s.title_alpha], [0.5, 1.5, 0.5]);
    assert_eq!([s.label_selected_alpha, s.label_alpha], [0.6, 0.3]);
    assert_eq!([s.label_width_share, s.toggle_w_ratio], [0.4, 1.4]);
    assert_eq!([s.toggle_on_alpha, s.toggle_off_alpha], [0.5, 0.4]);
    assert_eq!([s.knob_inset, s.knob_off_alpha], [5.0, 0.6]);
}

#[test]
fn both_themes_default_to_the_old_settings_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let s = t.settings;
        assert_eq!(
            [s.text_share, s.title_grow, s.title_alpha],
            [0.38, 1.2, 0.95]
        );
        assert_eq!([s.label_selected_alpha, s.label_alpha], [0.98, 0.7]);
        assert_eq!([s.label_width_share, s.toggle_w_ratio], [0.55, 1.1]);
        assert_eq!([s.toggle_on_alpha, s.toggle_off_alpha], [0.85, 0.2]);
        assert_eq!([s.knob_inset, s.knob_off_alpha], [3.0, 0.8]);
    }
}
