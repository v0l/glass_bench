use glass_bench_core::Rect;
use glass_bench_ui::Look;
use glass_bench_widgets::{Align, FixedMeasure, Id, Layout, Metrics, Space, Tree};

fn frame(t: &mut Tree, w: f32, cell_w: f32) {
    let m = Metrics::of(&Look::cinema().theme);
    t.begin(w, 400.0, [0.0; 4]);
    t.row().gap(Space::Md).align(Align::Start);
    t.custom(Id::new("a"), cell_w, 20.0);
    t.custom(Id::new("b"), 50.0, 20.0);
    t.end();
    t.finish();
    let mut meas = FixedMeasure::default();
    Layout {
        tree: t,
        m: &m,
        meas: &mut meas,
        offsets: &(),
    }
    .run();
}

fn rect_of(t: &Tree, name: &str) -> Rect {
    t.nodes[t.find(Id::new(name)).unwrap() as usize].rect
}

#[test]
fn an_unchanged_frame_reuses_the_cached_flow() {
    let mut t = Tree::new();
    frame(&mut t, 400.0, 100.0);
    let solved = t.flow.solved;
    frame(&mut t, 400.0, 100.0);
    assert_eq!(t.flow.solved, solved);
    assert!(t.flow.reused > 0);
}

#[test]
fn a_changed_width_relayouts_and_moves_the_rects() {
    let mut t = Tree::new();
    frame(&mut t, 400.0, 100.0);
    let before = rect_of(&t, "b");
    let solved = t.flow.solved;
    frame(&mut t, 400.0, 140.0);
    let after = rect_of(&t, "b");
    assert!(t.flow.solved > solved);
    assert_eq!(after.x - before.x, 40.0);
}

#[test]
fn a_changed_available_size_relayouts() {
    let mut t = Tree::new();
    frame(&mut t, 400.0, 100.0);
    let solved = t.flow.solved;
    frame(&mut t, 300.0, 100.0);
    assert!(t.flow.solved > solved);
}
