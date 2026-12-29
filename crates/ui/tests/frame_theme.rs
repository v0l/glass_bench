use glass_bench_core::Rect;
use glass_bench_core::dialog::Dialog;
use glass_bench_ui::*;

#[path = "themes/fixtures.rs"]
mod fixtures;

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * size * 0.5
    }
}

fn tokens(t: &Theme, part: Framed) -> Vec<f32> {
    match part {
        Framed::Panel => vec![
            t.radii.panel,
            t.panel.pad_min,
            t.panel.gap,
            t.glass.ring_width,
        ],
        Framed::Card => vec![t.radii.card, t.card.chip_inset, t.card.pill_gap],
        Framed::Skeleton => vec![t.radii.skeleton],
        Framed::ListRow => vec![t.list.row_radius, t.list.cell_pad, t.list.cell_gap],
        Framed::TextInput => vec![
            t.text_input.radius,
            t.text_input.pad,
            t.text_input.min_height,
        ],
        Framed::Segmented => vec![t.segmented.radius, t.segmented.pad, t.segmented.gap],
        Framed::SliderTrack => vec![t.slider.track_radius, t.slider.gap],
        Framed::Toast => vec![t.toast.radius, t.toast.pad],
        Framed::Settings => vec![t.settings.gap, t.settings.row_h],
        Framed::ChartBar => vec![t.chart.bar_radius],
        Framed::PlanTile => vec![t.plan.radius, t.plan.pad, t.plan.gap],
        Framed::ImageCard => vec![t.image_card_radius(), t.image_card.inset, t.image_card.gap],
    }
}

#[test]
fn one_frame_table_changes_every_framed_component() {
    let cinema = Theme::cinema();
    let flat = fixtures::flat(cinema);
    let rounded = fixtures::rounded(cinema);
    for part in Framed::ALL {
        let (c, f, r) = (
            tokens(&cinema, part),
            tokens(&flat, part),
            tokens(&rounded, part),
        );
        assert_ne!(f, r, "{} ignores the frame table", part.name());
        assert_ne!(c, f, "{} ignores the flat frame", part.name());
        assert_eq!(flat.frame_for(part).radius, 0.0, "{}", part.name());
    }
}

#[test]
fn a_component_override_changes_only_its_own_fields() {
    let r = fixtures::rounded(Theme::cinema());
    assert_eq!(r.frame.radius, 28.0);
    assert_eq!(r.radii.card, 36.0);
    assert_eq!(r.card.chip_inset, 40.0);
    assert_eq!(r.list.row_radius, 28.0);
    assert!(r.toast.radius.is_infinite());
    assert_eq!(r.toast.pad, 40.0);
}

#[test]
fn layouts_follow_the_theme_frame() {
    let area = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let flat = fixtures::flat(Theme::cinema());
    let rounded = fixtures::rounded(Theme::cinema());
    for (t, pad) in [(&flat, 6.0), (&rounded, 40.0)] {
        let f = panel_frame_with(&t.panel, area, 400.0, 300.0, 40.0);
        assert!(f.pad >= pad && f.pad <= pad + t.panel.pad_grow);
        let input = text_input_layout(t, Rect::new(0.0, 0.0, 400.0, 10.0));
        assert_eq!(input.text.x, pad);
        let s = settings_frame_with(&t.settings, area);
        assert_eq!(s.gap, t.frame.gap);
        let d = dialog_layout(
            &mut Fake,
            &Skin::new(*t),
            &Dialog::confirm("Title", "Body", "Yes", "No"),
            area,
        );
        assert!(d.frame.inner.x - d.frame.outer.x >= pad);
    }
    assert!(toast_height(&rounded) > toast_height(&flat));
}
