use glass_bench_ui::*;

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
