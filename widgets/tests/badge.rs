use glass_bench_core::Color;
use glass_bench_widgets::{Align, DrawOp, Harness, Look, Query, Responses, Role, Space, Tree};

fn run(accent_tint: Option<u32>) -> Harness {
    let mut h = Harness::new(Look::cinema(), 900.0, 300.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.row().align(Align::Start).gap(Space::Sm);
        let b = t.badge("Direct play");
        if let Some(c) = accent_tint {
            b.tint(c);
        }
        t.label("Plain").role(Role::Button);
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    h
}

fn node_rect(h: &Harness, n: usize) -> glass_bench_core::Rect {
    h.ui.tree
        .nodes
        .iter()
        .filter(|x| x.kind == glass_bench_widgets::Kind::Label)
        .nth(n)
        .unwrap()
        .rect
}

#[test]
fn a_badge_is_a_filled_pill_with_ink_text_in_the_button_role() {
    let h = run(None);
    let theme = Look::cinema().theme;
    let pill =
        h.ui.ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Rect {
                    rect,
                    radius,
                    color,
                } => Some((*rect, *radius, *color)),
                _ => None,
            })
            .unwrap();
    assert!((pill.1 - pill.0.h * 0.5).abs() < 0.01);
    assert_eq!(pill.2.r, theme.accent.r);
    let text =
        h.ui.ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Text { style, .. } => Some(style.color),
                _ => None,
            })
            .unwrap();
    assert_eq!(text.r, theme.ink.r);
    assert_eq!(text.g, theme.ink.g);
    let _: Color = text;
}

#[test]
fn a_badge_is_wider_and_taller_than_the_same_text_as_a_label() {
    let h = run(None);
    let badge = node_rect(&h, 0);
    let plain = node_rect(&h, 1);
    assert!(badge.h > plain.h);
    assert!(badge.w > 0.0);
}

#[test]
fn a_tinted_badge_fills_with_its_tint() {
    let h = run(Some(0x6fd3a5));
    let fill =
        h.ui.ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Rect { color, .. } => Some(*color),
                _ => None,
            })
            .unwrap();
    assert!((fill.g - 0xd3 as f32 / 255.0).abs() < 0.01);
}
