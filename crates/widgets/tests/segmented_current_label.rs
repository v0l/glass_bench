use glass_bench_widgets::{DrawOp, Harness, Id, Look, Query, Responses, Tree};

fn label_colour(sel: usize, label: &str) -> f32 {
    let mut h = Harness::new(Look::cinema(), 400.0, 300.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col();
        t.button(Id::new("first"), "First");
        t.segmented(Id::new("seg"), "One\nTwo", sel);
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    h.ui.ops
        .iter()
        .find_map(|o| match o {
            DrawOp::Text { style, s, .. }
                if h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize] == *label =>
            {
                Some(style.color.r)
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_current_segment_label_is_dark_on_its_light_fill() {
    assert!(label_colour(1, "Two") < 0.3);
    assert!(label_colour(1, "One") > 0.7);
}
