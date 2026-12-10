use glass_bench_core::Rect;
use glass_bench_core::focus::Key;
use glass_bench_core::keyboard::{Cell, Keyboard, Outcome};
use glass_bench_core::router::{Hits, Target};
use glass_bench_render::Painter;
use glass_bench_ui::*;

fn kb() -> Keyboard {
    Keyboard::qwerty(false, "Next")
}

#[test]
fn every_key_fits_inside_the_area_at_desktop_and_phone_widths() {
    for (w, h) in [
        (1280.0, 360.0),
        (1920.0, 520.0),
        (390.0, 300.0),
        (412.0, 320.0),
    ] {
        let k = kb();
        let area = Rect::new(0.0, 0.0, w, h);
        let l = keyboard_layout(&k, area, 96.0, 28.0);
        assert_eq!(l.keys.len(), 50 + 5, "{w}");
        for key in &l.keys {
            assert!(
                key.rect.x >= area.x - 0.01 && key.rect.right() <= area.right() + 0.01,
                "{w}x{h}"
            );
            assert!(
                key.rect.y >= area.y - 0.01 && key.rect.bottom() <= area.bottom() + 0.5,
                "{w}x{h}"
            );
            assert!(key.rect.w > 0.0 && key.rect.h > 0.0);
        }
    }
}

#[test]
fn keys_never_overlap() {
    let l = keyboard_layout(&kb(), Rect::new(0.0, 0.0, 412.0, 320.0), 96.0, 28.0);
    for (i, a) in l.keys.iter().enumerate() {
        for b in &l.keys[i + 1..] {
            assert!(a.rect.intersect(&b.rect).is_none(), "{:?} {:?}", a, b);
        }
    }
}

#[test]
fn a_tap_on_a_registered_key_types_it_through_the_hit_registry() {
    let mut k = kb();
    let l = keyboard_layout(&k, Rect::new(0.0, 0.0, 1280.0, 400.0), 96.0, 28.0);
    let mut hits = Hits::default();
    register_keys(&mut hits, &l);
    let q = l.keys.iter().find(|x| x.row == 1 && x.col == 0).unwrap();
    let (cx, cy) = q.rect.center();
    let Some(Target::Item(r, c)) = hits.at(cx, cy) else {
        panic!("no hit");
    };
    assert_eq!(k.tap(r, c), Outcome::None);
    assert_eq!(k.text(), "q");
    let done = l
        .keys
        .iter()
        .find(|x| x.row == k.layout().action_row() && x.col == 4)
        .unwrap();
    let (cx, cy) = done.rect.center();
    let Some(Target::Item(r, c)) = hits.at(cx, cy) else {
        panic!("no hit");
    };
    assert_eq!(k.tap(r, c), Outcome::Done);
}

#[test]
fn the_painter_draws_a_label_per_key_and_the_shift_state() {
    let skin = Skin::new(Theme::cinema());
    let mut k = kb();
    k.press(Key::Select);
    let l = keyboard_layout(&k, Rect::new(0.0, 0.0, 800.0, 360.0), 96.0, 28.0);
    let mut p = Painter::new(800.0, 360.0);
    keyboard(&mut p, &skin, &k, &l, focus_key(&k, 1.0));
    let runs = p.text_runs();
    assert!(runs.iter().any(|t| t == "Next"));
    assert!(runs.iter().any(|t| t == "Shift"));
    assert_eq!(runs.len(), 55);
    assert_eq!(k.cell(1, 0), Some(Cell::Char('q')));
}

#[test]
fn a_digit_layout_lays_out_with_the_same_function() {
    let k = Keyboard::new(glass_bench_core::keyboard::KeyLayout::digits(), false, "Go");
    let l = keyboard_layout(&k, Rect::new(0.0, 0.0, 390.0, 400.0), 96.0, 28.0);
    assert_eq!(l.keys.len(), 12 + 2);
}
