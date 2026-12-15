use glass_bench_widgets::{Align, DrawOp, Harness, Look, Mark, Query, Responses, Space, Tree};

fn painted(mark: Mark) -> Harness {
    let mut h = Harness::new(Look::cinema(), 400.0, 200.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.row().align(Align::Start).gap(Space::Sm);
        t.mark(mark);
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    h
}

fn shapes(h: &Harness) -> usize {
    h.ui.ops
        .iter()
        .filter(|o| matches!(o, DrawOp::Rect { .. } | DrawOp::Fx(_) | DrawOp::Text { .. }))
        .count()
}

fn size_of(h: &Harness) -> (f32, f32) {
    let n =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.kind == glass_bench_widgets::Kind::Glyph)
            .unwrap();
    (n.rect.w, n.rect.h)
}

#[test]
fn every_mark_draws_something_and_has_a_size() {
    for m in [Mark::Lock, Mark::Hd, Mark::Star] {
        let h = painted(m);
        assert!(shapes(&h) > 0, "{m:?}");
        let (w, hgt) = size_of(&h);
        assert!(w > 8.0 && hgt > 8.0, "{m:?} {w}x{hgt}");
    }
}

#[test]
fn the_hd_mark_reads_hd() {
    let h = painted(Mark::Hd);
    let text =
        h.ui.ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Text { s, .. } => {
                    Some(h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize].to_string())
                }
                _ => None,
            })
            .unwrap();
    assert_eq!(text, "HD");
}

#[test]
fn a_tinted_mark_draws_in_its_tint() {
    let mut h = Harness::new(Look::cinema(), 400.0, 200.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.row().align(Align::Start);
        t.mark(Mark::Star).tint(0xff3355);
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    let any_tinted = h.ui.ops.iter().any(|o| match o {
        DrawOp::Rect { color, .. } => (color.r - 1.0).abs() < 0.01 && (color.g - 0.2).abs() < 0.02,
        _ => false,
    });
    assert!(any_tinted);
}
