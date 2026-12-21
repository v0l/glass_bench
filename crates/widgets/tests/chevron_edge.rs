use glass_bench_core::Rect;
use glass_bench_widgets::{Align, FixedMeasure, Id, Layout, Look, Metrics, Space, Tree};

fn row_rects(summary: bool) -> (Rect, Rect) {
    let m = Metrics::of(&Look::cinema().theme);
    let mut t = Tree::new();
    t.begin(1000.0, 400.0, [0.0; 4]);
    t.col().align(Align::Stretch);
    t.list_row(Id::new("row")).h(60.0).gap(Space::Md);
    if summary {
        t.col().flex(1.0);
        t.label("Network").wrap_lines(1);
        t.label("Wifi").wrap_lines(1);
        t.end();
    } else {
        t.label("Audio").flex(1.0).wrap_lines(1);
    }
    t.chevron().id(Id::new("chevron"));
    t.end();
    t.end();
    t.finish();
    let mut meas = FixedMeasure::default();
    Layout {
        tree: &mut t,
        m: &m,
        meas: &mut meas,
        offsets: &(),
    }
    .run();
    let rect = |name: &str| t.nodes[t.find(Id::new(name)).unwrap() as usize].rect;
    (rect("row"), rect("chevron"))
}

fn content_right(row: Rect) -> f32 {
    let m = Metrics::of(&Look::cinema().theme);
    row.x + row.w - m.md
}

#[test]
fn a_chevron_after_a_flex_label_sits_at_the_row_content_edge() {
    let (row, chevron) = row_rects(false);
    assert_eq!(chevron.x + chevron.w, content_right(row));
}

#[test]
fn a_chevron_after_a_flex_column_sits_at_the_row_content_edge() {
    let (row, chevron) = row_rects(true);
    assert_eq!(chevron.x + chevron.w, content_right(row));
}
