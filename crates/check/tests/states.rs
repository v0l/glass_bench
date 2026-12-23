use glass_bench_check::*;
use glass_bench_core::{Color, Rect, Scale};
use glass_bench_paint::{Halo, Painter, Quality, TextStyle};
use glass_bench_render::TextEngine;

const NIGHT: Color = Color::new(0.04, 0.06, 0.09, 1.0);
const PAPER: Color = Color::new(0.95, 0.93, 0.9, 1.0);
const ROW: Rect = Rect::new(100.0, 100.0, 600.0, 60.0);
const BUTTON: Rect = Rect::new(500.0, 106.0, 160.0, 48.0);
const NEXT_ROW: Rect = Rect::new(100.0, 170.0, 600.0, 60.0);

fn page() -> Painter {
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(Rect::new(0.0, 0.0, 1280.0, 720.0), 0.0, NIGHT);
    p
}

fn label(p: &mut Painter, rect: Rect, text: &str, ink: Color) {
    p.text(
        rect.x + 16.0,
        rect.y + 10.0,
        text,
        TextStyle::new(24.0, 600, ink).width(rect.w - 32.0),
    );
}

fn judge(p: &Painter, controls: Vec<Control>) -> Report {
    let screen = Screen::new(p, Scale::fit(1280.0, 720.0, 720.0, 1280.0)).controls(controls);
    audit(&mut TextEngine::new(false), p, &screen)
}

fn white_button_on_a_white_row(button_fill: Color, button_ink: Color) -> Report {
    let mut p = page();
    p.fill(ROW, 24.0, PAPER);
    label(&mut p, ROW, "Deinterlace", NIGHT);
    p.fill(BUTTON, 24.0, button_fill);
    label(&mut p, BUTTON, "Auto", button_ink);
    judge(
        &p,
        vec![
            Control::new("Deinterlace", ROW).focused(true),
            Control::new("Auto", BUTTON).active(true).group("segment"),
        ],
    )
}

#[test]
fn a_white_button_on_a_white_highlighted_row_is_found() {
    let rep = white_button_on_a_white_row(PAPER, NIGHT);
    assert_eq!(rep.count(FindingKind::HiddenState), 1, "{}", rep.message());
    let m = rep.message();
    for part in ["\"Auto\"", "active", "1.00:1", "3.0:1", "242, 237, 230"] {
        assert!(m.contains(part), "{part} missing in {m}");
    }
}

#[test]
fn a_dark_button_on_a_white_highlighted_row_is_clean() {
    white_button_on_a_white_row(NIGHT, PAPER).assert_clean();
}

#[test]
fn a_tight_highlighted_row_is_still_the_ground_of_its_button() {
    let mut p = page();
    let tight = Rect::new(494.0, 100.0, 172.0, 60.0);
    p.fill(tight, 24.0, PAPER);
    p.fill(BUTTON, 24.0, PAPER);
    label(&mut p, BUTTON, "Auto", NIGHT);
    let rep = judge(
        &p,
        vec![
            Control::new("row", tight).focused(true).group("row"),
            Control::new("Auto", BUTTON).focused(true).group("button"),
        ],
    );
    assert_eq!(rep.count(FindingKind::HiddenState), 1, "{}", rep.message());
    assert!(rep.message().contains("\"Auto\""));
}

#[test]
fn a_ring_makes_a_focused_control_visible_and_a_faint_or_thin_one_does_not() {
    let ringed = |width: f32, alpha: f32| {
        let mut p = page();
        p.ring(ROW.inflate(1.0), 24.0, width, PAPER.alpha(alpha));
        label(&mut p, ROW, "Sound", PAPER);
        judge(&p, vec![Control::new("Sound", ROW).focused(true)])
    };
    ringed(3.0, 0.92).assert_clean();
    assert_eq!(ringed(3.0, 0.16).count(FindingKind::HiddenState), 1);
    assert_eq!(ringed(0.5, 0.92).count(FindingKind::HiddenState), 1);
}

#[test]
fn every_lit_state_needs_a_visible_fill_or_ring() {
    let lit: [fn(Control) -> Control; 4] = [
        |c| c.focused(true),
        |c| c.hovered(true),
        |c| c.pressed(true),
        |c| c.active(true),
    ];
    for set in lit {
        let mut p = page();
        p.fill(ROW, 24.0, PAPER.alpha(0.05));
        label(&mut p, ROW, "Sound", PAPER);
        let c = set(Control::new("Sound", ROW));
        let rep = judge(&p, vec![c.clone()]);
        assert_eq!(rep.count(FindingKind::HiddenState), 1, "{}", c.state);
        assert!(rep.message().contains(&c.state.to_string()));
    }
}

#[test]
fn a_resting_control_is_known_by_its_label_and_an_empty_one_is_found() {
    let mut p = page();
    label(&mut p, ROW, "Sound", PAPER);
    judge(&p, vec![Control::new("Sound", ROW)]).assert_clean();
    let p = page();
    let rep = judge(&p, vec![Control::new("Sound", ROW)]);
    assert_eq!(rep.count(FindingKind::HiddenState), 1);
    assert!(rep.message().contains("rest"));
}

#[test]
fn a_focused_row_that_looks_like_an_unfocused_sibling_is_found() {
    let two = |sibling: Color| {
        let mut p = page();
        p.fill(ROW, 24.0, PAPER);
        label(&mut p, ROW, "One", NIGHT);
        p.fill(NEXT_ROW, 24.0, sibling);
        judge(
            &p,
            vec![
                Control::new("One", ROW).focused(true).group("row"),
                Control::new("Two", NEXT_ROW).active(true).group("row"),
            ],
        )
    };
    let rep = two(PAPER);
    assert_eq!(rep.count(FindingKind::SameLook), 1);
    let m = rep.message();
    assert!(
        m.contains("\"One\"") && m.contains("\"Two\"") && m.contains("1.00:1"),
        "{m}"
    );
    assert_eq!(
        two(Color::new(0.3, 0.35, 0.4, 1.0)).count(FindingKind::SameLook),
        0
    );
}

#[test]
fn an_active_control_that_looks_like_a_resting_sibling_is_found() {
    let mut p = page();
    for (r, text) in [(ROW, "One"), (NEXT_ROW, "Two")] {
        p.fill(r, 24.0, PAPER);
        label(&mut p, r, text, NIGHT);
    }
    let rep = judge(
        &p,
        vec![
            Control::new("One", ROW).active(true),
            Control::new("Two", NEXT_ROW),
        ],
    );
    assert_eq!(rep.count(FindingKind::SameLook), 1, "{}", rep.message());
}

#[test]
fn a_ring_only_on_the_focused_sibling_tells_the_two_apart() {
    let mut p = page();
    for r in [ROW, NEXT_ROW] {
        p.fill(r, 24.0, PAPER);
    }
    p.ring(ROW.inflate(4.0), 28.0, 3.0, PAPER);
    let rep = judge(
        &p,
        vec![
            Control::new("One", ROW).focused(true),
            Control::new("Two", NEXT_ROW).active(true),
        ],
    );
    assert_eq!(rep.count(FindingKind::SameLook), 0, "{}", rep.message());
}

#[test]
fn a_picture_needs_a_ring_because_its_own_colour_is_unknown() {
    let shot = |ring: bool| {
        let mut p = page();
        p.image(
            glass_bench_paint::TextureId(9),
            ROW,
            12.0,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
        );
        if ring {
            p.ring(ROW.inflate(4.0), 16.0, 4.0, PAPER);
        }
        judge(&p, vec![Control::new("Poster", ROW).focused(true)])
    };
    assert_eq!(shot(false).count(FindingKind::HiddenState), 1);
    shot(true).assert_clean();
}

#[test]
fn a_focus_ring_cut_by_its_clip_is_found() {
    let ringed = |clip: Rect| {
        let mut p = page();
        p.push_clip(clip);
        p.fill(ROW, 24.0, NIGHT.mix(PAPER, 0.1));
        p.ring(ROW.inflate(4.0), 28.0, 3.0, PAPER);
        label(&mut p, ROW, "Update", PAPER);
        p.pop_clip();
        judge(&p, vec![Control::new("Update", ROW).focused(true)])
    };
    let rep = ringed(ROW);
    assert_eq!(rep.count(FindingKind::RingCut), 1, "{}", rep.message());
    assert!(rep.message().contains("\"Update\""));
    ringed(ROW.inflate(4.0)).assert_clean();
}

#[test]
fn a_focus_ring_that_crosses_its_own_label_is_found() {
    let titled = |size: f32| {
        let mut p = page();
        p.ring(ROW.inflate(4.0), 28.0, 3.0, PAPER);
        p.text(
            ROW.x + 16.0,
            ROW.y + 16.0,
            "Update",
            TextStyle::new(size, 600, PAPER),
        );
        judge(&p, vec![Control::new("Update", ROW).focused(true)])
    };
    let rep = titled(48.0);
    assert_eq!(
        rep.count(FindingKind::RingCrossesText),
        1,
        "{}",
        rep.message()
    );
    titled(24.0).assert_clean();
}

#[test]
fn a_label_squeezed_to_one_letter_per_line_is_found() {
    let squeezed = |width: f32| {
        let mut p = page();
        let style = TextStyle::new(24.0, 600, PAPER).width(width).lines(20);
        p.text(100.0, 100.0, "Text size", style);
        judge(&p, Vec::new())
    };
    let rep = squeezed(12.0);
    assert_eq!(rep.count(FindingKind::LetterColumn), 1, "{}", rep.message());
    assert_eq!(squeezed(300.0).count(FindingKind::LetterColumn), 0);
    assert_eq!(squeezed(60.0).count(FindingKind::LetterColumn), 0);
}

fn glowing_banner(p: &mut Painter, cut: bool) -> Vec<Control> {
    if cut {
        let halo = Halo {
            grow: 6.0,
            blur: 18.0,
            color: PAPER,
            ring_width: 3.0,
        };
        p.halo(ROW, 24.0, &halo);
    } else {
        p.glow(ROW.inflate(6.0), 30.0, 18.0, PAPER);
    }
    label(p, ROW, "Update ready", PAPER);
    vec![Control::new("Update ready", ROW).focused(true)]
}

#[test]
fn a_glow_over_a_see_through_face_and_its_label_is_found() {
    let mut p = page();
    let controls = glowing_banner(&mut p, false);
    let rep = judge(&p, controls);
    assert_eq!(rep.count(FindingKind::LowContrast), 1, "{}", rep.message());
    assert_eq!(rep.count(FindingKind::CoveredFace), 1, "{}", rep.message());
    let mut p = page();
    let controls = glowing_banner(&mut p, true);
    judge(&p, controls).assert_clean();
}

#[test]
fn a_halo_keeps_the_control_visible_on_every_quality_profile() {
    for q in Quality::ALL {
        let mut p = page();
        let controls = glowing_banner(&mut p, true);
        let screen = Screen::new(&p, Scale::fit(1280.0, 720.0, 720.0, 1280.0))
            .quality(q)
            .controls(controls);
        audit(&mut TextEngine::new(false), &p, &screen).assert_clean();
    }
}

#[test]
fn a_glow_counts_by_its_colour_just_outside_the_edge_and_only_where_it_is_drawn() {
    let glowing = |alpha: f32, blur: f32, drawn: bool| {
        let mut p = page();
        p.glow(ROW.inflate(4.0), 28.0, blur, PAPER.alpha(alpha));
        p.image(
            glass_bench_paint::TextureId(9),
            ROW,
            12.0,
            Rect::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
        );
        let screen = Screen::new(&p, Scale::fit(1280.0, 720.0, 720.0, 1280.0))
            .quality(if drawn { Quality::High } else { Quality::Low })
            .controls(vec![Control::new("Poster", ROW).focused(true)]);
        audit(&mut TextEngine::new(false), &p, &screen)
    };
    glowing(1.0, 18.0, true).assert_clean();
    let faint = glowing(0.3, 100.0, true);
    assert_eq!(
        faint.count(FindingKind::HiddenState),
        1,
        "{}",
        faint.message()
    );
    assert_eq!(glowing(1.0, 18.0, false).count(FindingKind::HiddenState), 1);
}

#[test]
fn a_ring_inside_a_picture_does_not_count_because_the_picture_is_unknown() {
    let mut p = page();
    p.fill(ROW, 12.0, PAPER);
    p.image(
        glass_bench_paint::TextureId(9),
        ROW,
        12.0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Color::WHITE,
    );
    p.ring(ROW.inflate(-2.0), 10.0, 3.0, PAPER);
    let rep = judge(&p, vec![Control::new("Poster", ROW).focused(true)]);
    assert_eq!(rep.count(FindingKind::HiddenState), 1, "{}", rep.message());
}

#[test]
fn a_control_scrolled_out_of_its_clip_is_not_judged() {
    let mut p = page();
    p.push_clip(Rect::new(0.0, 0.0, 1280.0, 90.0));
    p.fill(ROW, 24.0, PAPER);
    p.pop_clip();
    let off = Rect::new(100.0, 900.0, 600.0, 60.0);
    judge(&p, vec![Control::new("gone", off).focused(true)]).assert_clean();
}
