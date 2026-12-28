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

#[cfg(feature = "toml")]
#[test]
fn paper_and_ink_are_opaque_in_every_shipped_theme() {
    let flat = include_str!("themes/flat.toml");
    let rounded = include_str!("themes/rounded.toml");
    for t in [
        Theme::cinema(),
        Theme::daylight(),
        Theme::from_toml(Theme::cinema(), flat).unwrap(),
        Theme::from_toml(Theme::cinema(), rounded).unwrap(),
    ] {
        assert_eq!(t.paper.a, 1.0, "{}", t.name);
        assert_eq!(t.ink.a, 1.0, "{}", t.name);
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
    let ctx = Context {
        text_field: true,
        ..Context::default()
    };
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

fn painted(
    t: &Theme,
    area_w: f32,
    text: &str,
) -> (Painter, TextInputLayout, TextInputState, TextField) {
    let l = text_input_layout(t, Rect::new(10.0, 10.0, area_w, 48.0));
    let f = TextField::new(400).with_text(text);
    let mut s = TextInputState::new(t);
    fit(t, &l, &f, &mut s);
    let mut p = Painter::new(area_w + 40.0, 100.0);
    let skin = Skin::new(*t);
    text_input(&mut p, &skin, &mut Fake, &l, &f, &s, 1.0, "Search");
    (p, l, s, f)
}

#[test]
fn long_and_cjk_strings_paint_only_inside_the_field_at_phone_and_tv_widths() {
    let t = Theme::cinema();
    let cjk: String = "字".repeat(200);
    for w in [1280.0, 390.0] {
        for text in ["q".repeat(200), cjk.clone()] {
            let (p, l, s, f) = painted(&t, w, &text);
            let boxes = p.text_boxes();
            assert_eq!(boxes.len(), 1);
            let (run, x, _, _, _) = &boxes[0];
            assert!(text.ends_with(run.as_str()) || text.contains(run.as_str()));
            assert!(run.chars().count() < text.chars().count());
            assert!(*x >= l.bounds.x - 0.01, "starts at {x} for width {w}");
            let right = x + run.chars().count() as f32 * 10.0;
            assert!(
                right <= l.bounds.right() + 0.01,
                "ends at {right} for width {w}"
            );
            let c = text_input_caret_rect(&mut Fake, &t, &l, &f, &s);
            assert!(c.x >= l.text.x - 0.01 && c.right() <= l.text.right() + 0.01);
            let caret_x =
                l.text.x - s.scroll() + 10.0 * text[..f.display().caret].chars().count() as f32;
            assert!((c.x - caret_x).abs() < 0.01);
        }
    }
}

#[test]
fn the_painted_slice_stays_aligned_with_the_caret_and_the_selection() {
    let t = Theme::cinema();
    let text = "字".repeat(120);
    let (p, l, s, _) = painted(&t, 390.0, &text);
    let (run, x, _, _, _) = p.text_boxes().remove(0);
    let first = (x - (l.text.x - s.scroll())) / 10.0;
    assert!((first - first.round()).abs() < 0.001);
    assert!(run.chars().all(|c| c == '字'));
    let mut f = TextField::new(400).with_text(&text);
    f.apply(Edit::SelectAll);
    let mut s2 = TextInputState::new(&t);
    fit(&t, &l, &f, &mut s2);
    let g = text_input_geometry(&mut Fake, &t, &l, &f.display(), &s2);
    let sel = g.selection.unwrap();
    assert!(sel.x < l.text.x);
    let mut pp = Painter::new(430.0, 100.0);
    text_input(&mut pp, &Skin::new(t), &mut Fake, &l, &f, &s2, 1.0, "");
    for r in pp.text_boxes() {
        assert!(r.1 >= l.bounds.x - 0.01);
    }
}

#[test]
fn no_fill_skips_the_field_background() {
    let t = Theme::cinema();
    let l = text_input_layout(&t, Rect::new(10.0, 10.0, 300.0, 48.0));
    let f = TextField::new(20).with_text("abc");
    let s = TextInputState::new(&t);
    let skin = Skin::new(t);
    let mut filled = Painter::new(400.0, 100.0);
    let mut bare = Painter::new(400.0, 100.0);
    text_input(&mut filled, &skin, &mut Fake, &l, &f, &s, 1.0, "");
    text_input_with(
        &mut bare,
        &skin,
        &mut Fake,
        &l,
        &f,
        &s,
        1.0,
        "",
        TextInputOptions { fill: false },
    );
    assert!(bare.item_count() < filled.item_count());
    assert_eq!(bare.text_runs(), filled.text_runs());
}

mod caret_token {
    use std::sync::Arc;

    use super::*;
    use glass_bench_core::Color;
    use glass_bench_render::{Gpu, Renderer};

    fn dark_field_theme(caret: CaretColour) -> Theme {
        let mut t = Theme::cinema();
        t.ink = Color::hex(0x101014);
        t.paper = Color::hex(0xf2f2f2);
        t.text_input.caret = caret;
        t
    }

    struct Shot {
        w: usize,
        px: Vec<u8>,
        caret: Rect,
    }

    impl Shot {
        fn at(&self, x: f32, y: f32) -> [u8; 3] {
            let i = (y as usize * self.w + x as usize) * 4;
            [self.px[i], self.px[i + 1], self.px[i + 2]]
        }

        fn caret_pixel(&self) -> [u8; 3] {
            let y = self.caret.center().1;
            let from = self.caret.x.floor() as usize;
            (from..=self.caret.right().ceil() as usize)
                .map(|x| self.at(x as f32, y))
                .max_by_key(|p| p[0] as u32 + p[1] as u32 + p[2] as u32)
                .unwrap()
        }

        fn outside_caret(&self) -> Vec<u8> {
            let mut out = Vec::new();
            let h = self.px.len() / 4 / self.w;
            for y in 0..h {
                for x in 0..self.w {
                    let inside = (x as f32) >= self.caret.x - 1.0
                        && (x as f32) <= self.caret.right() + 1.0
                        && (y as f32) >= self.caret.y - 1.0
                        && (y as f32) <= self.caret.bottom() + 1.0;
                    if !inside {
                        let i = (y * self.w + x) * 4;
                        out.extend_from_slice(&self.px[i..i + 4]);
                    }
                }
            }
            out
        }
    }

    fn shot(r: &mut Renderer, t: Theme) -> Shot {
        shot_with(r, t, "")
    }

    fn shot_with(r: &mut Renderer, t: Theme, text: &str) -> Shot {
        let l = text_input_layout(&t, Rect::new(10.0, 10.0, 300.0, 48.0));
        let f = TextField::new(20).with_text(text);
        let mut s = TextInputState::new(&t);
        s.fit(r, &t.text_input, &l, &f.display(), t.type_scale.medium);
        let caret = text_input_caret_rect(r, &t, &l, &f, &s);
        let mut p = Painter::new(320.0, 70.0);
        p.fill(Rect::new(0.0, 0.0, 320.0, 70.0), 0.0, Color::hex(0x101014));
        text_input_with(
            &mut p,
            &Skin::new(t),
            r,
            &l,
            &f,
            &s,
            1.0,
            "",
            TextInputOptions { fill: false },
        );
        r.render(&p).unwrap();
        let (w, _, px) = r.read_rgba().unwrap();
        Shot {
            w: w as usize,
            px,
            caret,
        }
    }

    fn lum(c: [u8; 3]) -> u32 {
        c[0] as u32 + c[1] as u32 + c[2] as u32
    }

    #[test]
    fn the_default_caret_token_is_the_theme_ink() {
        let t = Theme::cinema();
        assert_eq!(t.text_input.caret, CaretColour::Auto);
        assert_eq!(text_input_caret_color(&t), t.ink.alpha(1.0));
    }

    #[test]
    fn the_paper_caret_is_light_on_a_dark_field_and_the_default_is_not() {
        let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
        let default = shot(&mut r, dark_field_theme(CaretColour::Auto));
        let paper = shot(&mut r, dark_field_theme(CaretColour::Paper));
        assert!(lum(paper.caret_pixel()) > 600, "{:?}", paper.caret_pixel());
        assert!(
            lum(default.caret_pixel()) < 200,
            "{:?}",
            default.caret_pixel()
        );
    }

    #[test]
    fn an_explicit_caret_colour_is_drawn_as_given() {
        let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
        let s = shot(
            &mut r,
            dark_field_theme(CaretColour::Explicit(Color::hex(0xff0000))),
        );
        let p = s.caret_pixel();
        assert!(p[0] > 200 && p[1] < 60 && p[2] < 60, "{p:?}");
    }

    #[test]
    fn the_caret_token_leaves_the_text_and_field_pixels_alone() {
        let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
        let default = shot_with(&mut r, dark_field_theme(CaretColour::Ink), "abc");
        let paper = shot_with(&mut r, dark_field_theme(CaretColour::Paper), "abc");
        assert_eq!(default.outside_caret(), paper.outside_caret());
    }
}

mod real_measure {
    use std::sync::Arc;

    use super::*;
    use glass_bench_render::{Gpu, Renderer};

    fn field_state(
        r: &mut Renderer,
        t: &Theme,
        l: &TextInputLayout,
        f: &TextField,
        s: &mut TextInputState,
    ) -> TextInputGeometry {
        s.fit(r, &t.text_input, l, &f.display(), t.type_scale.medium);
        text_input_geometry(r, t, l, &f.display(), s)
    }

    fn type_text(f: &mut TextField, s: &str) {
        f.apply(Edit::Insert(s.to_string()));
    }

    #[test]
    fn spaces_move_the_caret_by_the_space_advance_and_selections_cover_them() {
        let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
        let t = Theme::cinema();
        let l = text_input_layout(&t, Rect::new(0.0, 0.0, 400.0, 48.0));
        let mut s = TextInputState::new(&t);
        let mut f = TextField::new(400);
        let weight = t.type_scale.medium;
        let adv = r.width("a b", l.size, weight) - r.width("ab", l.size, weight);
        assert!(adv > 1.0);

        type_text(&mut f, "a");
        let a = field_state(&mut r, &t, &l, &f, &mut s).caret.x;
        type_text(&mut f, " ");
        let b = field_state(&mut r, &t, &l, &f, &mut s).caret.x;
        assert!((b - a - adv).abs() < 0.01, "{a} {b} {adv}");
        type_text(&mut f, "  ");
        let c = field_state(&mut r, &t, &l, &f, &mut s).caret.x;
        assert!((c - a - 3.0 * adv).abs() < 0.01, "{a} {c} {adv}");

        f.apply(Edit::SelectAll);
        let sel = field_state(&mut r, &t, &l, &f, &mut s).selection.unwrap();
        let full = r.width("a   ", l.size, weight);
        assert!((sel.w - full).abs() < 0.01, "{} {full}", sel.w);

        let mut lead = TextField::new(400);
        type_text(&mut lead, " ");
        let x0 = field_state(&mut r, &t, &l, &lead, &mut s).caret.x;
        type_text(&mut lead, " ");
        let x1 = field_state(&mut r, &t, &l, &lead, &mut s).caret.x;
        assert!((x1 - x0 - adv).abs() < 0.01);
        assert!((x0 - l.text.x - adv).abs() < 0.01);
    }

    #[test]
    fn the_field_scrolls_to_keep_the_caret_visible_after_many_spaces() {
        let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
        let t = Theme::cinema();
        let l = text_input_layout(&t, Rect::new(0.0, 0.0, 200.0, 48.0));
        let mut s = TextInputState::new(&t);
        let mut f = TextField::new(400);
        type_text(&mut f, "a");
        for _ in 0..60 {
            type_text(&mut f, " ");
            let g = field_state(&mut r, &t, &l, &f, &mut s);
            assert!(g.caret.right() <= l.text.right() + 0.01, "{:?}", g.caret);
            assert!(g.caret.x >= l.text.x - 0.01);
        }
        assert!(s.scroll() > 0.0);
    }
}
