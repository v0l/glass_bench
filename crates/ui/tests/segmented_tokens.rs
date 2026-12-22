#![cfg(feature = "toml")]

use glass_bench_ui::*;

const STYLED: &str = r##"
[tokens.segmented]
track_ring_alpha = 0.4
press_alpha = 0.3
select_min = 0.05
count_lit_alpha = 0.2
text_slack = 9.0
"##;

#[test]
fn every_new_segmented_token_loads_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    assert_eq!(t.segmented.track_ring_alpha, 0.4);
    assert_eq!(t.segmented.press_alpha, 0.3);
    assert_eq!(t.segmented.select_min, 0.05);
    assert_eq!(t.segmented.count_lit_alpha, 0.2);
    assert_eq!(t.segmented.text_slack, 9.0);
}

#[test]
fn both_themes_default_to_the_old_segmented_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(t.segmented.track_ring_alpha, 0.12);
        assert_eq!(t.segmented.press_alpha, 0.12);
        assert_eq!(t.segmented.select_min, 0.01);
        assert_eq!(t.segmented.count_lit_alpha, 0.7);
        assert_eq!(t.segmented.text_slack, 4.0);
    }
}
