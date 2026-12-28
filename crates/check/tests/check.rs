use glass_bench_check::*;
use glass_bench_core::{Color, Rect, Scale};
use glass_bench_paint::{Painter, TextStyle};
use glass_bench_render::TextEngine;
use glass_bench_ui::contrast_ratio;

fn engine() -> TextEngine {
    TextEngine::new(false)
}

fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w, h)
}

fn screen(p: &Painter) -> Screen {
    Screen::new(p, Scale::fit(1280.0, 720.0, 720.0, 1280.0))
}

fn ink() -> Color {
    Color::new(0.05, 0.05, 0.08, 1.0)
}

fn style(color: Color) -> TextStyle {
    TextStyle::new(30.0, 500, color)
}

#[test]
fn rects_touching_edge_to_edge_overlap_only_at_negative_tolerance() {
    let a = r(0.0, 0.0, 10.0, 10.0);
    let b = r(10.0, 0.0, 10.0, 10.0);
    assert!(!overlaps(a, b, 0.0));
    assert!(overlaps(a, b, -0.5));
    assert!(overlaps(a, r(9.0, 9.0, 10.0, 10.0), 0.0));
    assert!(!overlaps(a, r(9.0, 9.0, 10.0, 10.0), 1.0));
}

#[test]
fn overlapping_pairs_lists_every_pair_with_area_and_labels() {
    let items = [
        Labelled::new("a", r(0.0, 0.0, 10.0, 10.0)),
        Labelled::new("b", r(5.0, 5.0, 10.0, 10.0)),
        Labelled::new("c", r(8.0, 0.0, 4.0, 10.0)),
        Labelled::new("d", r(100.0, 100.0, 5.0, 5.0)),
    ];
    let pairs = overlapping_pairs(&items, 0.0);
    assert_eq!(pairs.len(), 3);
    assert_eq!(
        (pairs[0].a.label.as_str(), pairs[0].b.label.as_str()),
        ("a", "b")
    );
    assert_eq!(pairs[0].area, 25.0);
    assert_eq!(pairs[1].area, 20.0);
}

#[test]
fn outside_reports_each_side_that_leaves_the_container() {
    let outer = r(0.0, 0.0, 100.0, 100.0);
    assert_eq!(outside(r(10.0, 10.0, 50.0, 50.0), outer, 0.0), None);
    let o = outside(r(-4.0, 90.0, 120.0, 20.0), outer, 0.0).unwrap();
    assert_eq!((o.left, o.top, o.right, o.bottom), (4.0, 0.0, 16.0, 10.0));
    assert_eq!(outside(r(-0.4, 0.0, 10.0, 10.0), outer, 0.5), None);
}

#[test]
fn black_on_white_is_twenty_one_to_one() {
    let c = contrast(Color::BLACK, Color::WHITE);
    assert!((c - 21.0).abs() < 1e-3, "{c}");
}

#[test]
fn grey_777_on_white_fails_normal_and_passes_large() {
    let grey = Color::hex(0x777777);
    let c = contrast(grey, Color::WHITE);
    assert_eq!(c, contrast_ratio(grey, Color::WHITE));
    assert!(c > 4.4 && c < 4.5, "{c}");
    assert!(!contrast_ok(grey, Color::WHITE, ContrastKind::Normal));
    assert!(contrast_ok(grey, Color::WHITE, ContrastKind::Large));
    assert!(contrast_ok(grey, Color::WHITE, ContrastKind::NonText));
}

#[test]
fn contrast_kind_uses_the_wcag_ratios_and_size_classes() {
    assert_eq!(ContrastKind::Normal.needed(), 4.5);
    assert_eq!(ContrastKind::Large.needed(), 3.0);
    assert_eq!(ContrastKind::NonText.needed(), 3.0);
    assert_eq!(ContrastKind::for_text(16.0, 400), ContrastKind::Normal);
    assert_eq!(ContrastKind::for_text(24.0, 400), ContrastKind::Large);
    assert_eq!(ContrastKind::for_text(19.0, 700), ContrastKind::Large);
    assert_eq!(ContrastKind::for_text(19.0, 400), ContrastKind::Normal);
}

#[test]
fn translucent_text_composites_over_a_gradient_panel_before_the_ratio() {
    let bg = effective_background(&[Fill::gradient(Color::BLACK, Color::WHITE)]);
    let mid = 0.5;
    assert!((bg.r - mid).abs() < 1e-6 && bg.a == 1.0);
    let fg = Color::new(1.0, 1.0, 1.0, 0.5);
    let composited = Color::new(0.75, 0.75, 0.75, 1.0);
    let expected = contrast_ratio(composited, Color::new(0.5, 0.5, 0.5, 1.0));
    assert!((contrast(fg, bg) - expected).abs() < 1e-5);
    assert!(contrast(fg, bg) < contrast(Color::WHITE, bg));
}

#[test]
fn effective_background_stacks_fills_bottom_up() {
    let stack = [
        Fill::flat(Color::new(1.0, 0.0, 0.0, 1.0)),
        Fill::flat(Color::new(0.0, 0.0, 1.0, 0.5)),
    ];
    let bg = effective_background(&stack);
    assert!((bg.r - 0.5).abs() < 1e-6 && (bg.b - 0.5).abs() < 1e-6 && bg.g == 0.0);
}

#[test]
fn tap_target_uses_the_given_minimum_in_dp() {
    let rect = r(0.0, 0.0, 100.0, 60.0);
    assert!(tap_target_ok(rect, 1.5, 40.0));
    assert!(!tap_target_ok(rect, 1.5, 41.0));
    assert!(!tap_target_ok(r(0.0, 0.0, 200.0, 30.0), 1.0, 44.0));
}

#[test]
fn a_long_word_in_a_narrow_box_is_split_mid_word_and_with_room_it_is_not() {
    let mut e = engine();
    let s = style(Color::WHITE);
    let word = "Supercalifragilisticexpialidocious";
    let narrow = wrap_report(&mut e, word, &s, 150.0);
    assert!(narrow.line_count >= 2, "{narrow:?}");
    assert!(words_split_mid_word(&narrow), "{narrow:?}");
    let roomy = wrap_report(&mut e, word, &s, 900.0);
    assert_eq!(roomy.line_count, 1);
    assert!(!words_split_mid_word(&roomy));
    assert_eq!(roomy.overflow, 0.0);
    assert!(roomy.widest > 0.0 && !roomy.truncated);
}

#[test]
fn wrapping_between_words_is_not_a_mid_word_split() {
    let mut e = engine();
    let rep = wrap_report(
        &mut e,
        "Episode three of the long running series",
        &style(Color::WHITE),
        260.0,
    );
    assert!(rep.line_count >= 2);
    assert!(!words_split_mid_word(&rep), "{rep:?}");
    assert!(rep.overflow == 0.0);
}

#[test]
fn a_hyphen_at_the_break_is_not_a_mid_word_split() {
    let lines = vec!["well-".to_string(), "known".to_string()];
    assert_eq!(split_line("well-known", &lines), None);
    let lines = vec!["wellkn".to_string(), "own".to_string()];
    assert_eq!(split_line("wellknown", &lines), Some(0));
}

#[test]
fn two_overlapping_labels_give_one_overlap_naming_both() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::WHITE);
    p.text(100.0, 100.0, "First label", style(ink()));
    p.text(110.0, 108.0, "Second label", style(ink()));
    let rep = Scene::audit(&mut e, &p, &screen(&p));
    assert_eq!(rep.findings.len(), 1, "{}", rep.message());
    let Finding::Overlap { a, b, area } = &rep.findings[0] else {
        panic!("{}", rep.message());
    };
    assert_eq!(
        (a.label.as_str(), b.label.as_str()),
        ("First label", "Second label")
    );
    assert!(*area > 0.0);
}

#[test]
fn text_a_scroll_has_moved_out_of_view_is_not_clipped() {
    let mut e = engine();
    let mut p = Painter::new(400.0, 300.0);
    p.fill(r(0.0, 0.0, 400.0, 300.0), 0.0, Color::WHITE);
    p.push_clip(r(-6.0, 0.0, 412.0, 306.0));
    p.text(20.0, 800.0, "Below the fold", style(ink()));
    p.text(20.0, 280.0, "Cut by the fold", style(ink()));
    p.fill(r(20.0, 700.0, 200.0, 60.0), 0.0, Color::WHITE);
    p.text(30.0, 710.0, "Tag", style(ink()));
    p.pop_clip();
    let rep = Scene::audit(&mut e, &p, &screen(&p));
    assert!(rep.is_clean(), "{}", rep.message());
}

#[test]
fn a_clipped_label_gives_one_finding() {
    let mut e = engine();
    let mut p = Painter::new(400.0, 300.0);
    p.fill(r(0.0, 0.0, 400.0, 300.0), 0.0, Color::WHITE);
    p.text(330.0, 100.0, "Runs off the edge", style(ink()));
    let rep = Scene::audit(&mut e, &p, &screen(&p));
    assert_eq!(rep.findings.len(), 1, "{}", rep.message());
    assert!(matches!(&rep.findings[0], Finding::Clipped { by, .. } if by.right > 0.0));
}

#[test]
fn a_truncated_label_gives_one_finding() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::WHITE);
    p.text(
        100.0,
        100.0,
        "A title that is far too long to fit on a single line of this width",
        style(ink()).width(200.0).lines(1),
    );
    let rep = Scene::audit(&mut e, &p, &screen(&p));
    assert_eq!(rep.findings.len(), 1, "{}", rep.message());
    assert!(
        matches!(&rep.findings[0], Finding::Truncated { shown, .. } if shown.ends_with('\u{2026}'))
    );
}

#[test]
fn contrast_over_a_three_stop_fill_uses_the_two_stops_around_the_label() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.gradient_stops(
        r(0.0, 0.0, 1280.0, 720.0),
        0.0,
        [Color::WHITE, Color::BLACK, Color::BLACK],
        90.0,
    );
    let white = TextStyle::new(20.0, 400, Color::WHITE);
    p.text(1000.0, 100.0, "Dark half", white);
    p.text(40.0, 300.0, "Light half", white);
    let rep = Scene::audit(&mut e, &p, &screen(&p));
    assert_eq!(rep.findings.len(), 1, "{}", rep.message());
    assert!(rep.message().contains("Light half"), "{}", rep.message());
}

#[test]
fn a_low_contrast_label_gives_one_finding() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::WHITE);
    p.text(
        100.0,
        100.0,
        "Pale",
        TextStyle::new(20.0, 400, Color::hex(0xbbbbbb)),
    );
    let rep = Scene::audit(&mut e, &p, &screen(&p));
    assert_eq!(rep.findings.len(), 1, "{}", rep.message());
    let Finding::LowContrast { ratio, needed, .. } = rep.findings[0] else {
        panic!("{}", rep.message());
    };
    assert!(ratio < needed && needed == 4.5);
}

#[test]
fn a_mid_word_wrap_gives_one_finding() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::WHITE);
    p.text(
        100.0,
        100.0,
        "Supercalifragilisticexpialidocious",
        style(ink()).width(150.0),
    );
    let rep = Scene::audit(&mut e, &p, &screen(&p));
    assert_eq!(rep.count(FindingKind::MidWordWrap), 1, "{}", rep.message());
}

#[test]
fn a_tiny_target_gives_one_finding() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::WHITE);
    let sc = screen(&p)
        .min_touch_dp(44.0)
        .target("close", r(10.0, 10.0, 20.0, 20.0));
    let rep = Scene::audit(&mut e, &p, &sc);
    assert_eq!(rep.findings.len(), 1);
    assert!(matches!(&rep.findings[0], Finding::TinyTarget { dp, .. } if *dp < 44.0));
}

#[test]
fn text_over_its_own_panel_is_fine_and_over_a_foreign_panel_is_an_overlap() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::WHITE);
    p.fill(r(80.0, 80.0, 400.0, 100.0), 12.0, Color::hex(0xe0e0e0));
    p.text(100.0, 100.0, "Inside", style(ink()));
    let clean = Scene::audit(&mut e, &p, &screen(&p));
    assert!(clean.is_clean(), "{}", clean.message());
    p.fill(r(600.0, 80.0, 300.0, 100.0), 12.0, Color::hex(0xe0e0e0));
    p.text(560.0, 100.0, "Straddles the next panel", style(ink()));
    let dirty = Scene::audit(&mut e, &p, &screen(&p));
    assert!(
        dirty.count(FindingKind::Overlap) >= 1,
        "{}",
        dirty.message()
    );
}

#[test]
fn a_panel_is_only_as_big_as_its_clip() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::WHITE);
    p.text(100.0, 70.0, "Above", style(ink()));
    p.push_clip(r(0.0, 140.0, 1280.0, 580.0));
    p.fill(r(80.0, 80.0, 400.0, 200.0), 12.0, Color::hex(0xe0e0e0));
    p.pop_clip();
    let report = Scene::audit(&mut e, &p, &screen(&p));
    assert!(report.is_clean(), "{}", report.message());
}

#[test]
fn contrast_is_judged_over_the_fill_under_the_text() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::BLACK);
    p.fill(r(80.0, 80.0, 400.0, 100.0), 12.0, Color::WHITE);
    p.text(100.0, 100.0, "Dark on light", style(ink()));
    p.text(600.0, 100.0, "Dark on dark", style(ink()));
    let rep = Scene::audit(&mut e, &p, &screen(&p));
    assert_eq!(rep.count(FindingKind::LowContrast), 1, "{}", rep.message());
    assert_eq!(rep.findings[0].labels(), vec!["Dark on dark"]);
}

#[test]
fn assert_clean_passes_on_a_clean_scene() {
    let mut e = engine();
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(r(0.0, 0.0, 1280.0, 720.0), 0.0, Color::WHITE);
    p.text(100.0, 100.0, "Hello", style(ink()));
    Scene::audit(&mut e, &p, &screen(&p)).assert_clean();
}

fn dirty_report() -> Report {
    let mut e = engine();
    let mut p = Painter::new(400.0, 300.0);
    p.fill(r(0.0, 0.0, 400.0, 300.0), 0.0, Color::WHITE);
    p.text(100.0, 100.0, "One", style(ink()));
    p.text(105.0, 104.0, "Two", style(ink()));
    p.text(340.0, 200.0, "Runs off the edge", style(ink()));
    Scene::audit(&mut e, &p, &screen(&p))
}

#[test]
#[should_panic(expected = "scene audit found 2 problem(s)")]
fn assert_clean_panics_with_every_finding_in_one_message() {
    dirty_report().assert_clean();
}

#[test]
fn the_message_lists_coordinates_labels_and_a_fix() {
    let m = dirty_report().message();
    assert!(
        m.contains("\"One\"") && m.contains("\"Two\"") && m.contains("Runs off the edge"),
        "{m}"
    );
    assert!(m.contains("100,100") && m.contains("Fix:"), "{m}");
}

#[test]
fn an_allow_with_a_reason_silences_one_finding_and_is_printed() {
    let rep = dirty_report().allow(
        FindingKind::Clipped,
        "Runs off the edge",
        "scrolls in from the right",
    );
    assert_eq!(rep.remaining().len(), 1);
    assert!(rep.used_allows()[0].contains("scrolls in from the right"));
    assert!(rep.message().contains("scrolls in from the right"));
    let all = rep.allow(FindingKind::Overlap, "One", "stacked on purpose");
    all.assert_clean();
}
