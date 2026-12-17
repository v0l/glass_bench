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
    keyboard(&mut p, &skin, &mut Soft, &k, &l, focus_key(&k, 1.0));
    let runs = p.text_runs();
    assert!(runs.iter().any(|t| t == "Next"));
    assert!(runs.iter().any(|t| t == "Shift"));
    assert_eq!(runs.len(), 55);
    assert_eq!(k.cell(1, 0), Some(Cell::Char('q')));
}

#[test]
fn a_single_key_draws_its_label_and_lights_with_focus() {
    let skin = Skin::new(Theme::cinema());
    let rect = Rect::new(10.0, 10.0, 96.0, 80.0);
    let mut rest = Painter::new(200.0, 120.0);
    key(
        &mut rest,
        &skin,
        &mut Glyphs,
        rect,
        "q",
        0.0,
        KeyTone::Plain,
    );
    assert_eq!(rest.text_runs(), vec!["q".to_string()]);
    let mut lit = Painter::new(200.0, 120.0);
    key(&mut lit, &skin, &mut Glyphs, rect, "q", 1.0, KeyTone::Plain);
    assert!(lit.item_count() > rest.item_count());
}

#[test]
fn the_keyboard_draws_each_key_through_the_single_key_part() {
    let skin = Skin::new(Theme::cinema());
    let k = kb();
    let l = keyboard_layout(&k, Rect::new(0.0, 0.0, 800.0, 360.0), 96.0, 28.0);
    let mut whole = Painter::new(800.0, 360.0);
    keyboard(&mut whole, &skin, &mut Soft, &k, &l, None);
    let mut parts = Painter::new(800.0, 360.0);
    for kr in &l.keys {
        let cell = k.cell(kr.row, kr.col).unwrap();
        let tone = KeyTone::of(cell, k.shift);
        key(
            &mut parts,
            &skin,
            &mut Soft,
            kr.rect,
            &k.label(cell),
            0.0,
            tone,
        );
    }
    assert_eq!(whole.item_count(), parts.item_count());
    assert_eq!(whole.text_runs(), parts.text_runs());
}

struct Soft;

impl glass_bench_paint::TextMeasurer for Soft {
    fn measure_text(
        &mut self,
        text: &str,
        style: &glass_bench_paint::TextStyle,
    ) -> glass_bench_paint::TextMetrics {
        let mut g = Glyphs;
        glass_bench_paint::TextMetrics {
            width: TextMeasure::width(&mut g, text, style.size, style.weight),
            height: style.size,
            lines: 1,
            truncated: false,
        }
    }
}

#[test]
fn a_digit_layout_lays_out_with_the_same_function() {
    let k = Keyboard::new(glass_bench_core::keyboard::KeyLayout::digits(), false, "Go");
    let l = keyboard_layout(&k, Rect::new(0.0, 0.0, 390.0, 400.0), 96.0, 28.0);
    assert_eq!(l.keys.len(), 12 + 2);
}

struct Glyphs;

impl TextMeasure for Glyphs {
    fn width(&mut self, text: &str, size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * size
    }
}

struct Wide(f32);

impl TextMeasure for Wide {
    fn width(&mut self, text: &str, size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * size * self.0
    }
}

#[test]
fn a_key_label_is_sized_so_its_measured_width_fits_the_key() {
    let skin = Skin::new(Theme::cinema());
    let inset = skin.theme.spacing.control_inset * 2.0;
    for glyph_em in [0.5, 0.62, 1.0, 1.4] {
        for w in [24.0, 31.0, 44.0, 96.0] {
            let rect = Rect::new(0.0, 0.0, w, 42.0);
            let size = key_label_size(&mut Wide(glyph_em), &skin, rect, "@");
            assert!(
                size * glyph_em <= (w - inset).max(0.0) + 0.01,
                "{glyph_em} {w}"
            );
            assert!(size <= 42.0 * 0.42 + 0.5);
        }
    }
}

#[test]
fn wide_glyphs_fit_a_narrow_key_at_phone_and_tiny_widths() {
    let skin = Skin::new(Theme::cinema());
    let inset = skin.theme.spacing.control_inset * 2.0;
    for h in [28.0_f32.sqrt() * 28.0, 28.0, 42.0] {
        for w in [28.0_f32.sqrt() * 28.0, 28.0, 31.0, 44.0, 96.0] {
            for label in ["@", "%", "W", "m"] {
                for glyph_em in [0.62, 1.0, 1.4] {
                    let rect = Rect::new(0.0, 0.0, w, h);
                    let size = key_label_size(&mut Wide(glyph_em), &skin, rect, label);
                    let drawn = size * glyph_em;
                    assert!(
                        drawn <= (w - inset).max(0.0) + 0.01,
                        "{label} {glyph_em} {w}x{h}"
                    );
                    assert!(size <= h * 0.42 + 0.5, "{label} {glyph_em} {w}x{h}");
                }
            }
        }
    }
}

#[test]
fn the_plain_key_painter_sizes_wide_glyphs_from_the_measured_fit() {
    let skin = Skin::new(Theme::cinema());
    let inset = skin.theme.spacing.control_inset * 2.0;
    for (screen_w, screen_h) in [(390.0_f32, 844.0), (360.0, 640.0)] {
        let k = kb();
        let area = Rect::new(0.0, 0.0, screen_w, screen_h * 0.6);
        let l = keyboard_layout(&k, area, 96.0, 28.0);
        let rect = l.keys[0].rect;
        for label in ["@", "%", "W", "m"] {
            let mut p = Painter::new(screen_w, screen_h);
            key(
                &mut p,
                &skin,
                &mut Wide(1.4),
                rect,
                label,
                0.0,
                KeyTone::Plain,
            );
            let style = text_style(&p, label);
            let drawn = style.size * 1.4;
            assert!(
                drawn <= (rect.w - inset).max(0.0) + 0.01,
                "{label} {screen_w}x{screen_h} key {:?}",
                rect
            );
        }
    }
}

#[test]
fn keyboard_fitted_measures_through_a_text_measurer() {
    let skin = Skin::new(Theme::cinema());
    let k = kb();
    let l = keyboard_layout(&k, Rect::new(0.0, 0.0, 390.0, 300.0), 96.0, 28.0);
    let mut p = Painter::new(390.0, 300.0);
    keyboard_fitted(&mut p, &skin, &mut Glyphs, &k, &l, None);
    assert_eq!(p.text_runs().len(), 55);
}

fn text_style<'a>(p: &'a Painter, text: &str) -> &'a glass_bench_paint::TextStyle {
    p.items
        .iter()
        .find_map(|i| match i {
            glass_bench_paint::Item::Text(t) if t.text == text => Some(&t.style),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_key_painter_has_no_literal_size_estimate_left() {
    let src = include_str!("../src/keyboard.rs");
    let body: String = src
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!body.contains("0.62"), "a literal size estimate is back");
    for line in body.lines() {
        let t = line.trim();
        if t.starts_with("let size =") {
            assert!(
                t.contains("key_label_size"),
                "key size not computed through key_label_size: {t}"
            );
        }
    }
}
