use glass_bench_core::Rect;
use glass_bench_widgets::{Cmd, DrawOp, Harness, Id, Look, Query, Responses, Tree};

fn button_fill_alpha(on: bool) -> f32 {
    strongest(on, |c, r| match c {
        Cmd::Fill { rect, color, .. } if *rect == r => Some(color.a),
        _ => None,
    })
}

fn button_ring_alpha(on: bool) -> f32 {
    strongest(on, |c, r| match c {
        Cmd::Ring { rect, color, .. } if *rect == r => Some(color.a),
        _ => None,
    })
}

fn strongest(on: bool, alpha: fn(&Cmd, Rect) -> Option<f32>) -> f32 {
    let mut h = Harness::new(Look::cinema(), 400.0, 300.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col();
        t.button(Id::new("first"), "First");
        t.button(Id::new("pill"), "Music").selected(on);
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    let i = h.ui.tree.find(Id::new("pill")).unwrap();
    let r = h.ui.tree.nodes[i as usize].rect;
    h.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Fx(c) => alpha(c, r),
            _ => None,
        })
        .fold(0.0, f32::max)
}

#[test]
fn a_selected_button_draws_the_active_fill_and_an_unselected_one_does_not() {
    let theme = Look::cinema().theme;
    assert_eq!(button_fill_alpha(true), theme.list.selected_alpha);
    assert!(button_fill_alpha(false) < 0.01);
    assert_eq!(button_ring_alpha(true), theme.focus.selected_ring_alpha);
    assert_eq!(button_ring_alpha(false), 0.0);
}
