use glass_bench_widgets::{Cmd, DrawOp, Harness, Id, Look, Query, Responses, Tree};

fn button_fill_alpha(on: bool) -> f32 {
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
            DrawOp::Fx(Cmd::Fill { rect, color, .. }) if *rect == r => Some(color.a),
            _ => None,
        })
        .fold(0.0, f32::max)
}

#[test]
fn a_selected_button_draws_the_active_fill_and_an_unselected_one_does_not() {
    assert!(button_fill_alpha(true) > 0.5);
    assert!(button_fill_alpha(false) < 0.01);
}
