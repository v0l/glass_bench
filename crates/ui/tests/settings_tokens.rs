use glass_bench_ui::*;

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
