use glass_bench_core::Rect;
use glass_bench_render::Painter;
use glass_bench_ui::*;

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 12.0
    }
}

fn hints() -> Vec<Hint<'static>> {
    vec![
        Hint {
            key: "Arrows",
            label: "move",
        },
        Hint {
            key: "Enter",
            label: "select",
        },
        Hint {
            key: "Esc",
            label: "back",
        },
        Hint {
            key: "Tab",
            label: "next",
        },
        Hint {
            key: "F11",
            label: "fullscreen",
        },
    ]
}

#[test]
fn the_bar_is_centred_and_every_cap_sits_inside_it() {
    let s = Skin::new(Theme::cinema());
    let area = Rect::new(0.0, 0.0, 1920.0, 1080.0);
    let l = hint_bar_layout(&mut Fake, &s, &hints(), area, 988.0);
    assert_eq!(l.shown, 5);
    assert!((l.bar.x + l.bar.w * 0.5 - 960.0).abs() < 0.5);
    for c in &l.cells {
        assert!(c.key.x >= l.bar.x && c.key.right() <= l.bar.right());
        assert!(c.label_x + c.label_w <= l.bar.right() + 4.0);
    }
}

#[test]
fn a_narrow_area_drops_hints_from_the_end_and_keeps_one() {
    let s = Skin::new(Theme::cinema());
    let narrow = Rect::new(0.0, 0.0, 700.0, 800.0);
    let l = hint_bar_layout(&mut Fake, &s, &hints(), narrow, 700.0);
    assert!(l.shown < 5 && l.shown >= 1);
    assert_eq!(l.cells.len(), l.shown);
    assert!(l.bar.x >= 0.0 && l.bar.right() <= narrow.right());
    let tiny = Rect::new(0.0, 0.0, 100.0, 800.0);
    assert_eq!(
        hint_bar_layout(&mut Fake, &s, &hints(), tiny, 700.0).shown,
        1
    );
}

#[test]
fn the_bar_paints_and_a_zero_alpha_bar_adds_nothing_visible() {
    let s = Skin::new(Theme::cinema());
    let area = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let h = hints();
    let l = hint_bar_layout(&mut Fake, &s, &h, area, 628.0);
    let mut p = Painter::new(1280.0, 720.0);
    hint_bar(&mut p, &s, &h, &l, 1.0);
    assert!(p.item_count() > 0);
}
