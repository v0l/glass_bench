use glass_bench_core::Rect;
use glass_bench_ui::*;

fn styled(base: Theme) -> Theme {
    let mut t = base;
    t.text_input.selection_radius = 7.0;
    t.text_input.text_alpha = 0.5;
    t.text_input.slice_slack = 9.0;
    t.text_input.caret_min_fade = 0.2;
    t.text_input.radius = 10.0;
    t.text_input.min_height = 80.0;
    t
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
fn a_theme_changes_input_height_at_phone_and_desktop_width() {
    for w in [358.0, 1232.0] {
        for base in [Theme::cinema(), Theme::daylight()] {
            let styled = styled(base);
            let area = Rect::new(10.0, 10.0, w, 48.0);
            let a = text_input_layout(&base, area);
            let b = text_input_layout(&styled, area);
            assert!(b.bounds.h > a.bounds.h);
        }
    }
}
