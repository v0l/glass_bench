use glass_bench_widgets::effects::Cmd;
use glass_bench_widgets::{DrawOp, Harness, Id, Look, Query, Responses, Tree};

const ROW: Id = Id::new("row");
const OTHER: Id = Id::new("other");

fn fills(focused: bool) -> Vec<(f32, f32, f32)> {
    let mut h = Harness::new(Look::cinema(), 600.0, 300.0);
    h.ui.set_focus(if focused { ROW } else { OTHER });
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col();
        t.list_row(OTHER).w(500.0).h(60.0);
        t.end();
        t.list_row(ROW).w(500.0).h(80.0);
        t.progress(0.5).w(300.0).h(8.0);
        t.end();
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    h.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Fx(Cmd::Fill { rect, color, .. }) if rect.h < 10.0 => {
                Some((rect.w, color.r, color.a))
            }
            DrawOp::Rect { rect, color, .. } if rect.h < 10.0 => Some((rect.w, color.r, color.a)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_progress_bar_in_a_focused_row_draws_dark_on_the_light_focus_fill() {
    let rest = fills(false);
    let lit = fills(true);
    assert!(rest.len() >= 2 && lit.len() >= 2, "{rest:?} {lit:?}");
    let fill_of = |v: &Vec<(f32, f32, f32)>| v.iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
    assert!(fill_of(&rest) > 0.5, "paper on a dark row: {rest:?}");
    assert!(fill_of(&lit) < 0.3, "ink on the light focus fill: {lit:?}");
}
