use glass_bench_core::input::{KeyName, Mods};
use glass_bench_widgets::{Align, Harness, Id, Look, Query, Responses, Tree};

fn field_screen(t: &mut Tree) {
    t.col().align(Align::Start);
    t.button(Id::new("before"), "Before");
    t.field(Id::new("name"), "Name").w(400.0);
    t.button(Id::new("after"), "After");
    t.end();
}

fn ready() -> Harness {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| field_screen(t);
    h.settle(&mut build);
    h.key(KeyName::Down);
    h.step(0.016, &mut build);
    h.key(KeyName::Enter);
    h.step(0.016, &mut build);
    h
}

fn step(h: &mut Harness) {
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| field_screen(t);
    h.step(0.016, &mut build);
}

fn name() -> Id {
    Id::new("name")
}

#[test]
fn typing_and_backspace_edit_the_text() {
    let mut h = ready();
    h.type_text("hello");
    step(&mut h);
    assert_eq!(h.ui.field_text(name()), "hello");
    h.key(KeyName::Backspace);
    step(&mut h);
    assert_eq!(h.ui.field_text(name()), "hell");
    assert!(h.response(name()).changed);
}

#[test]
fn tap_places_the_caret_at_the_nearest_boundary() {
    let mut h = ready();
    h.type_text("abcdef");
    step(&mut h);
    let r = h.rect(name());
    let geo = h.ui.field_geometry(name()).unwrap();
    let char_w = (geo.caret.x - geo.text_x) / 6.0;
    h.tap(geo.text_x + char_w * 2.2, r.y + r.h * 0.5);
    step(&mut h);
    let geo = h.ui.field_geometry(name()).unwrap();
    assert!(((geo.caret.x - geo.text_x) / char_w - 2.0).abs() < 0.01);
    h.type_text("X");
    step(&mut h);
    assert_eq!(h.ui.field_text(name()), "abXcdef");
}

#[test]
fn select_all_then_type_replaces_and_selection_is_measured() {
    let mut h = ready();
    h.type_text("abc");
    step(&mut h);
    h.key_with(
        KeyName::Char('a'),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    step(&mut h);
    let geo = h.ui.field_geometry(name()).unwrap();
    let sel = geo.selection.unwrap();
    assert!((sel.w - (geo.caret.x - geo.text_x)).abs() < 0.01);
    assert!(sel.w > 0.0);
    h.type_text("z");
    step(&mut h);
    assert_eq!(h.ui.field_text(name()), "z");
}

#[test]
fn paste_goes_through_the_hook_and_copy_fills_the_clipboard_out() {
    let mut h = ready();
    h.key_with(
        KeyName::Char('v'),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    step(&mut h);
    assert!(h.ui.want_paste);
    h.ui.paste("pasted");
    step(&mut h);
    assert_eq!(h.ui.field_text(name()), "pasted");
    assert!(!h.ui.want_paste);
    h.key_with(
        KeyName::Char('a'),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    h.key_with(
        KeyName::Char('c'),
        Mods {
            ctrl: true,
            ..Mods::default()
        },
    );
    step(&mut h);
    assert_eq!(h.ui.clipboard_out.as_deref(), Some("pasted"));
}

#[test]
fn focused_field_owns_navigation_keys_until_up_or_down() {
    let mut h = ready();
    h.type_text("ab");
    step(&mut h);
    h.key(KeyName::Left);
    step(&mut h);
    assert_eq!(h.focus(), Some(name()));
    let geo = h.ui.field_geometry(name()).unwrap();
    let char_w = (geo.text_x + 2.0 * 0.0 - geo.text_x).abs();
    let _ = char_w;
    h.type_text("X");
    step(&mut h);
    assert_eq!(h.ui.field_text(name()), "aXb");
    h.key(KeyName::Down);
    step(&mut h);
    assert_eq!(h.focus(), Some(Id::new("after")));
}

#[test]
fn the_ime_caret_follows_the_text_of_the_typed_field_only() {
    let mut h = ready();
    step(&mut h);
    let empty = h.ui.ime_caret().unwrap();
    h.type_text("abc");
    step(&mut h);
    let after = h.ui.ime_caret().unwrap();
    assert!(after.x > empty.x, "{after:?} {empty:?}");
    assert_eq!(after, h.ui.field_geometry(name()).unwrap().caret);
    h.ui.text.blur();
    assert_eq!(h.ui.ime_caret(), None);
}

#[test]
fn ime_preedit_is_drawn_underlined_and_measured_then_commit_inserts() {
    let mut h = ready();
    h.type_text("ab");
    step(&mut h);
    h.ime_preedit("かな", Some((0, 6)));
    step(&mut h);
    let geo = h.ui.field_geometry(name()).unwrap();
    let under = geo.preedit.unwrap();
    let size = h.ui.metrics().text_body;
    let expect = 2.0 * size * 0.5;
    assert!(
        (under.w - expect).abs() < 0.01,
        "underline {} vs {}",
        under.w,
        expect
    );
    assert!(under.h > 0.0 && under.h < 6.0);
    h.ui.paint_ops();
    assert!(h.ui.ops.iter().any(|o| matches!(
        o,
        glass_bench_widgets::DrawOp::Rect { rect, .. } if (rect.w - under.w).abs() < 0.01 && (rect.y - under.y).abs() < 0.01
    )));
    h.ime_commit("かな");
    step(&mut h);
    assert_eq!(h.ui.field_text(name()), "abかな");
    assert!(h.ui.field_geometry(name()).unwrap().preedit.is_none());
}

#[test]
fn long_text_scrolls_to_keep_the_caret_inside_the_field() {
    let mut h = ready();
    h.type_text("0123456789012345678901234567890123456789012345678901234567890123456789");
    step(&mut h);
    let r = h.rect(name());
    let geo = h.ui.field_geometry(name()).unwrap();
    assert!(geo.caret.x <= r.right());
    assert!(geo.caret.x >= r.x);
    assert!(geo.text_x < r.x);
}

#[test]
fn typing_letters_in_a_field_never_triggers_type_ahead_focus() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        t.field(Id::new("name"), "Name");
        t.button(Id::new("zed"), "Zed");
        t.end();
    };
    h.settle(&mut build);
    h.key(KeyName::Enter);
    h.step(0.016, &mut build);
    h.type_text("z");
    h.step(0.016, &mut build);
    assert_eq!(h.focus(), Some(Id::new("name")));
    assert_eq!(h.ui.field_text(Id::new("name")), "z");
}

mod caret_token {
    use super::*;
    use glass_bench_core::Color;
    use glass_bench_ui::CaretColour;
    use glass_bench_widgets::DrawOp;

    fn caret_colour(caret: CaretColour) -> (Color, Color, Color) {
        let mut look = Look::cinema();
        look.theme.text_input.caret = caret;
        let (ink, paper) = (look.theme.ink, look.theme.paper);
        let mut h = Harness::new(look, 900.0, 700.0);
        let mut build = |t: &mut Tree, _: &Responses, _: &Query| field_screen(t);
        h.settle(&mut build);
        h.key(KeyName::Down);
        h.step(0.016, &mut build);
        h.key(KeyName::Enter);
        h.step(0.016, &mut build);
        h.type_text("abc");
        h.step(0.016, &mut build);
        h.ui.paint_ops();
        let caret = h.ui.field_geometry(name()).unwrap().caret;
        let c =
            h.ui.ops
                .iter()
                .find_map(|o| match o {
                    DrawOp::Rect { rect, color, .. } if *rect == caret => Some(*color),
                    _ => None,
                })
                .expect("caret op");
        (c, ink, paper)
    }

    #[test]
    fn auto_draws_the_paper_caret_on_the_dark_field() {
        let (c, _, paper) = caret_colour(CaretColour::Auto);
        assert_eq!(c, paper.alpha(1.0));
    }

    #[test]
    fn paper_and_ink_mean_the_same_colour_as_on_the_free_function_path() {
        let (c, _, paper) = caret_colour(CaretColour::Paper);
        assert_eq!(c, paper.alpha(1.0));
        let (c, ink, _) = caret_colour(CaretColour::Ink);
        assert_eq!(c, ink.alpha(1.0));
    }

    #[test]
    fn an_explicit_caret_colour_is_drawn_as_given() {
        let red = Color::hex(0xff0000);
        let (c, _, _) = caret_colour(CaretColour::Explicit(red));
        assert_eq!(c, red.alpha(1.0));
    }
}
