use glass_bench_widgets::{Align, DrawOp, Harness, Id, Look, Query, Responses, Space, Tree};

fn painted(wrap: bool, pad: Space) -> (f32, f32, f32) {
    let mut h = Harness::new(Look::cinema(), 320.0, 300.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        let l = t
            .label("a title long enough to wrap onto a second line of a narrow window")
            .id(Id::new("title"))
            .pad(pad);
        if wrap {
            l.wrap_lines(3);
        }
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    let rect = h.ui.responses.get(Id::new("title")).rect;
    h.ui.ops
        .iter()
        .find_map(|o| match o {
            DrawOp::Text { x, y, style, .. } => {
                Some((*x - rect.x, *y - rect.y, rect.w - style.max_width.unwrap()))
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_padded_label_paints_its_text_inside_the_padding() {
    for wrap in [false, true] {
        assert_eq!(painted(wrap, Space::None), (0.0, 0.0, 0.0), "wrap {wrap}");
        let (x, y, narrower) = painted(wrap, Space::Md);
        assert!(x > 0.0, "wrap {wrap}: text starts at the edge");
        assert_eq!(x, y, "wrap {wrap}");
        assert!((narrower - x * 2.0).abs() < 0.01, "wrap {wrap}: {narrower}");
    }
}
