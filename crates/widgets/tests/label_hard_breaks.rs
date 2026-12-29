use glass_bench_core::Rect;
use glass_bench_widgets::{Align, FixedMeasure, Id, Layout, Look, Metrics, Role, Tree};

fn label(text: &str, max_lines: usize) -> (Rect, String, f32) {
    let m = Metrics::of(&Look::cinema().theme);
    let mut t = Tree::new();
    t.begin(1000.0, 400.0, [0.0; 4]);
    t.col().align(Align::Stretch);
    t.label(text).id(Id::new("label")).wrap_lines(max_lines);
    t.end();
    t.finish();
    Layout {
        tree: &mut t,
        m: &m,
        meas: &mut FixedMeasure::default(),
        offsets: &(),
    }
    .run();
    let n = t.nodes[t.find(Id::new("label")).unwrap() as usize];
    let shown = t.text[n.text.0 as usize..(n.text.0 + n.text.1) as usize].to_string();
    (n.rect, shown, m.text(Role::Body).0 * m.line)
}

#[test]
fn a_wrapped_label_is_as_tall_as_its_hard_lines() {
    for (text, max_lines, lines, shown) in [
        ("first line", 6, 1, "first line"),
        ("first line\nsecond line", 6, 2, "first line\nsecond line"),
        ("first\r\nsecond\nthird", 6, 3, "first\nsecond\nthird"),
        ("first\n\nsecond\n", 6, 2, "first\nsecond"),
        ("first\nsecond\nthird", 2, 2, "first\nsecond\nthird"),
    ] {
        let (rect, got, line) = label(text, max_lines);
        assert_eq!(rect.h, lines as f32 * line, "{text:?}");
        assert_eq!(got, shown, "{text:?}");
    }
}
