use glass_bench_core::Rect;
use glass_bench_core::dialog::Dialog;
use glass_bench_core::router::{Hits, Target};
use glass_bench_render::Painter;
use glass_bench_ui::*;

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 14.0
    }
}

#[test]
fn a_panel_frame_stays_inside_the_area_at_phone_and_tv_sizes() {
    for (w, h) in [
        (1920.0, 1080.0),
        (390.0, 844.0),
        (412.0, 900.0),
        (1280.0, 720.0),
    ] {
        let area = Rect::new(0.0, 0.0, w, h);
        let f = panel_frame(area, 800.0, 600.0, 40.0);
        assert!(f.outer.x >= 0.0 && f.outer.right() <= w);
        assert!(f.outer.y >= 0.0 && f.outer.bottom() <= h);
        assert!(f.inner.w > 0.0 && f.inner.h > 0.0);
    }
}

#[test]
fn dialog_buttons_fit_and_meet_the_touch_minimum() {
    let skin = Skin::new(Theme::cinema());
    let d = Dialog::confirm(
        "Keep these settings?",
        "They revert in 10 seconds.",
        "Keep",
        "Revert",
    );
    for (w, h) in [(1920.0, 1080.0), (390.0, 844.0)] {
        let area = Rect::new(0.0, 0.0, w, h);
        let l = dialog_layout(&mut Fake, &skin, &d, area);
        for b in &l.buttons {
            assert!(b.h >= 44.0);
            assert!(b.x >= l.frame.outer.x && b.right() <= l.frame.outer.right());
            assert!(b.bottom() <= l.frame.outer.bottom());
        }
        for (i, a) in l.buttons.iter().enumerate() {
            for b in &l.buttons[i + 1..] {
                assert!(a.intersect(b).is_none());
            }
        }
    }
}

#[test]
fn long_labels_stack_the_buttons_on_a_narrow_screen() {
    let skin = Skin::new(Theme::cinema());
    let d = Dialog::new(
        "Install update",
        "x",
        &["Install now and restart", "Install tonight", "Not now"],
    );
    let l = dialog_layout(&mut Fake, &skin, &d, Rect::new(0.0, 0.0, 390.0, 844.0));
    assert!(l.stacked);
    assert!(l.buttons[1].y > l.buttons[0].y);
}

#[test]
fn a_tap_on_a_registered_button_chooses_it() {
    let skin = Skin::new(Theme::cinema());
    let mut d = Dialog::confirm("t", "b", "Keep", "Revert");
    let l = dialog_layout(&mut Fake, &skin, &d, Rect::new(0.0, 0.0, 1280.0, 720.0));
    let mut hits = Hits::default();
    register_dialog(&mut hits, &l);
    let (x, y) = l.buttons[1].center();
    let Some(Target::Item(_, c)) = hits.at(x, y) else {
        panic!("no hit");
    };
    assert_eq!(d.tap(c), glass_bench_core::dialog::DialogResult::Chose(1));
}

#[test]
fn the_dialog_draws_title_body_and_every_button() {
    let skin = Skin::new(Theme::cinema());
    let d = Dialog::confirm("Keep these settings?", "Body", "Keep", "Revert");
    let l = dialog_layout(&mut Fake, &skin, &d, Rect::new(0.0, 0.0, 1280.0, 720.0));
    let mut p = Painter::new(1280.0, 720.0);
    dialog(&mut p, &skin, &d, &l, 1.0);
    let runs = p.text_runs();
    for t in ["Keep these settings?", "Body", "Keep", "Revert"] {
        assert!(runs.iter().any(|r| r == t), "{t}");
    }
}
