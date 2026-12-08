use glass_bench_core::Rect;
use glass_bench_core::input::{Command, Context, Event, Ime, Input};
use glass_bench_core::text_field::{Edit, TextField};
use glass_bench_render::Painter;
use glass_bench_ui::*;

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 10.0
    }
}

fn setup(w: f32) -> (Theme, TextInputLayout) {
    let t = Theme::cinema();
    let l = text_input_layout(&t, Rect::new(10.0, 10.0, w, 48.0));
    (t, l)
}

fn fit(t: &Theme, l: &TextInputLayout, f: &TextField, s: &mut TextInputState) {
    s.fit(
        &mut Fake,
        &t.text_input,
        l,
        &f.display(),
        t.type_scale.medium,
    );
}

#[test]
fn the_caret_reaches_three_to_one_against_the_focused_fill_in_every_theme() {
    fn lin(c: f32) -> f32 {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    fn lum(c: glass_bench_core::Color) -> f32 {
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }
    for t in [
        Theme::cinema(),
        Theme::daylight(),
        Theme::cinema().with_high_contrast(true),
    ] {
        let a = lum(text_input_caret_color(&t));
        let b = lum(text_input_focused_fill(&t));
        let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(ratio >= 3.0, "{} caret contrast {ratio:.2}", t.name);
    }
}

#[test]
fn caret_blinks_and_resets_on_typing() {
    let t = Theme::cinema();
    let mut s = TextInputState::new(&t);
    assert!(s.caret_visible());
    s.step(0.6);
    assert!(!s.caret_visible());
    s.touch();
    assert!(s.caret_visible());
    let r = TextInputState::new(&t.with_reduced_motion(true));
    let mut r = r;
    r.step(0.6);
    assert!(r.caret_visible());
}

#[test]
fn scroll_keeps_the_caret_visible_in_both_directions() {
    let (t, l) = setup(200.0);
    let mut f = TextField::new(200).with_text(&"a".repeat(60));
    let mut s = TextInputState::new(&t);
    fit(&t, &l, &f, &mut s);
    assert!(s.scroll() > 0.0);
    let c = text_input_caret_rect(&mut Fake, &t, &l, &f, &s);
    assert!(c.x >= l.text.x && c.right() <= l.text.right() + 0.01);
    f.apply(Edit::Home { extend: false });
    fit(&t, &l, &f, &mut s);
    assert_eq!(s.scroll(), 0.0);
    let c = text_input_caret_rect(&mut Fake, &t, &l, &f, &s);
    assert_eq!(c.x, l.text.x);
}

#[test]
fn short_text_does_not_scroll() {
    let (t, l) = setup(300.0);
    let f = TextField::new(20).with_text("hi");
    let mut s = TextInputState::new(&t);
    fit(&t, &l, &f, &mut s);
    assert_eq!(s.scroll(), 0.0);
}

#[test]
fn selection_rect_spans_the_selected_text() {
    let (t, l) = setup(300.0);
    let mut f = TextField::new(20).with_text("hello");
    f.apply(Edit::SelectAll);
    let s = TextInputState::new(&t);
    let g = text_input_geometry(&mut Fake, &t, &l, &f.display(), &s);
    let sel = g.selection.unwrap();
    assert_eq!(sel.x, l.text.x);
    assert_eq!(sel.w, 50.0);
}

#[test]
fn preedit_gets_an_underline_and_the_caret_follows_its_cursor() {
    let (t, l) = setup(300.0);
    let mut f = TextField::new(20).with_text("ab");
    f.apply(Edit::Preedit {
        text: "xyz".into(),
        cursor: Some((1, 1)),
    });
    let s = TextInputState::new(&t);
    let d = f.display();
    let g = text_input_geometry(&mut Fake, &t, &l, &d, &s);
    let u = g.underline.unwrap();
    assert_eq!(u.x, l.text.x + 20.0);
    assert_eq!(u.w, 30.0);
    assert_eq!(g.caret.x, l.text.x + 30.0);
}

#[test]
fn secret_fields_draw_bullets_not_the_text() {
    let (t, l) = setup(300.0);
    let skin = Skin::new(t);
    let f = TextField::new(20).secret().with_text("hunter2");
    let s = TextInputState::new(&t);
    let mut p = Painter::new(400.0, 100.0);
    text_input(&mut p, &skin, &mut Fake, &l, &f, &s, 1.0, "Password");
    let runs = p.text_runs();
    assert_eq!(runs.len(), 1);
    assert!(!runs[0].contains("hunter2"));
    assert_eq!(runs[0].chars().count(), 7);
}

#[test]
fn empty_field_shows_the_placeholder() {
    let (t, l) = setup(300.0);
    let skin = Skin::new(t);
    let f = TextField::new(20);
    let s = TextInputState::new(&t);
    let mut p = Painter::new(400.0, 100.0);
    text_input(&mut p, &skin, &mut Fake, &l, &f, &s, 0.0, "Name");
    assert_eq!(p.text_runs(), vec!["Name".to_string()]);
}

#[test]
fn caret_rect_stays_inside_the_field_on_a_phone() {
    let (t, l) = setup(350.0);
    let f = TextField::new(200).with_text(&"w".repeat(100));
    let mut s = TextInputState::new(&t);
    fit(&t, &l, &f, &mut s);
    let c = text_input_caret_rect(&mut Fake, &t, &l, &f, &s);
    assert!(l.bounds.contains(c.x, c.y + 1.0));
    assert!(c.right() <= l.bounds.right());
}

#[test]
fn a_tap_maps_to_the_nearest_character_boundary() {
    let (t, l) = setup(300.0);
    let f = TextField::new(20).with_text("hello");
    let s = TextInputState::new(&t);
    assert_eq!(
        text_input_index_at(&mut Fake, &t, &l, &f, &s, l.text.x + 24.0),
        2
    );
    assert_eq!(
        text_input_index_at(&mut Fake, &t, &l, &f, &s, l.text.x - 50.0),
        0
    );
    assert_eq!(
        text_input_index_at(&mut Fake, &t, &l, &f, &s, l.text.x + 500.0),
        5
    );
}

#[test]
fn ime_events_drive_the_field_through_input_routing() {
    let mut input = Input::new(false);
    let mut f = TextField::new(20);
    let ctx = Context { text_field: true };
    let events = [
        Event::Ime(Ime::Preedit {
            text: "ni".into(),
            cursor: Some((2, 2)),
        }),
        Event::Ime(Ime::Commit("你".into())),
    ];
    let mut saw_preedit = false;
    for e in events {
        for c in input.handle(e, ctx) {
            if let Command::Edit(e) = c {
                f.apply(e);
            }
        }
        saw_preedit |= f.composing();
    }
    assert!(saw_preedit);
    assert!(!f.composing());
    assert_eq!(f.text(), "你");
}
