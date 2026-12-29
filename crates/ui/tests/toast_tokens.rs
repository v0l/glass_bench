use glass_bench_ui::*;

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
        let mut styled = base;
        styled.toast.height_pad_factor = 2.4;
        assert!(toast_height(&styled) > toast_height(&base));
    }
}
