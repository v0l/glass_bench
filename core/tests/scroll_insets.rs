use glass_bench_core::scroll::{FocusVia, ScrollConfig, ScrollTarget, Scroller};

const ROW: f32 = 50.0;
const VIEW: f32 = 400.0;
const ANCHOR: f32 = 0.38;

fn settle(s: &mut Scroller) {
    for _ in 0..600 {
        s.step(1.0 / 60.0);
    }
}

fn list(rows: usize) -> Scroller {
    let mut s = Scroller::new(ScrollConfig {
        target: ScrollTarget::new(ANCHOR),
        ..ScrollConfig::default()
    });
    s.set_extent(rows as f32 * ROW, VIEW);
    s
}

fn last_centre(s: &Scroller) -> f32 {
    19.0 * ROW + ROW * 0.5 - s.offset()
}

#[test]
fn the_last_row_lands_on_the_anchor_line_with_the_trailing_inset() {
    let mut s = list(20);
    let trailing = s.config().target.trailing_for(ROW, VIEW);
    s.set_insets(0.0, trailing);
    s.focus_item(19.0 * ROW, ROW, FocusVia::Key);
    settle(&mut s);
    assert!((last_centre(&s) - VIEW * ANCHOR).abs() < 0.01);
}

#[test]
fn the_last_row_stops_at_the_bottom_edge_without_the_inset() {
    let mut s = list(20);
    s.focus_item(19.0 * ROW, ROW, FocusVia::Key);
    settle(&mut s);
    assert!(last_centre(&s) > VIEW * ANCHOR + 1.0);
    assert_eq!(s.offset(), s.max());
}
