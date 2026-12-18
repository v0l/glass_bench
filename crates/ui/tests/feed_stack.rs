use glass_bench_core::Rect;
use glass_bench_render::Painter;
use glass_bench_ui::input::TextMeasure;
use glass_bench_ui::*;

struct Mono;

impl TextMeasure for Mono {
    fn width(&mut self, text: &str, size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * size * 0.5
    }
}

fn theme(reduced: bool) -> Theme {
    let mut t = Theme::cinema();
    t.reduced_motion = reduced;
    t
}

fn layout(th: &Theme, w: f32, h: f32, lines: usize) -> FeedLayout {
    FeedLayout::new(th, Rect::new(0.0, 0.0, w, h), lines, 1.0)
}

fn run(st: &mut FeedStack, secs: f32) {
    let mut t = 0.0;
    while t < secs {
        st.step(1.0 / 60.0);
        t += 1.0 / 60.0;
    }
}

#[test]
fn count_is_derived_from_area_and_row_height() {
    let th = theme(false);
    let a = layout(&th, 400.0, 300.0, 2);
    let b = layout(&th, 400.0, 600.0, 2);
    assert!(b.count > a.count);
    assert_eq!(
        a.count,
        (((300.0 + a.gap) / (a.row_h + a.gap)).floor() as usize).max(1)
    );
    assert!(a.used_height() <= 300.0 + 0.001);
    let tall = layout(&th, 400.0, 300.0, 4);
    assert!(tall.count <= a.count);
}

#[test]
fn rows_are_anchored_to_the_bottom_and_newest_is_lowest() {
    let th = theme(true);
    let l = layout(&th, 400.0, 400.0, 1);
    let mut st = FeedStack::new(&th, l);
    st.push(FeedRowSpec::new("a", "one", 10.0));
    st.push(FeedRowSpec::new("b", "two", 10.0));
    st.step(0.016);
    let v = st.views();
    assert_eq!(v[1].slot, 0.0);
    assert_eq!(v[0].slot, 1.0);
    assert!((l.row_rect(0.0).bottom() - 400.0).abs() < 0.001);
    assert!(l.row_rect(1.0).bottom() < l.row_rect(0.0).y);
}

#[test]
fn overflow_retires_the_oldest_row() {
    let th = theme(true);
    let l = layout(&th, 400.0, 300.0, 1);
    let mut st = FeedStack::new(&th, l);
    for i in 0..l.count + 2 {
        st.push(FeedRowSpec::new("n", format!("row {i}"), 100.0));
    }
    assert_eq!(st.active(), l.count);
    run(&mut st, 1.0);
    assert_eq!(st.views().len(), l.count);
}

#[test]
fn each_row_expires_on_its_own_lifetime() {
    let th = theme(false);
    let l = layout(&th, 400.0, 400.0, 1);
    let mut st = FeedStack::new(&th, l);
    st.push(FeedRowSpec::new("short", "x", 1.0));
    st.push(FeedRowSpec::new("long", "y", 5.0));
    run(&mut st, 0.5);
    assert_eq!(st.active(), 2);
    run(&mut st, 1.5);
    assert_eq!(st.active(), 1);
    run(&mut st, 5.0);
    assert!(st.is_empty());
    assert!(st.is_settled());
}

#[test]
fn fade_in_and_out_are_springs_unless_motion_is_reduced() {
    let th = theme(false);
    let l = layout(&th, 400.0, 400.0, 1);
    let mut st = FeedStack::new(&th, l);
    st.push(FeedRowSpec::new("a", "b", 1.0));
    st.step(1.0 / 60.0);
    let a = st.views()[0].alpha;
    assert!(a > 0.0 && a < 1.0);
    run(&mut st, 0.6);
    assert!(st.views()[0].alpha > 0.95);
    run(&mut st, 0.6);
    let leaving = st.views();
    assert!(leaving.is_empty() || (leaving[0].leaving && leaving[0].alpha < 1.0));
}

#[test]
fn reduced_motion_snaps_in_and_out() {
    let th = theme(true);
    let l = layout(&th, 400.0, 400.0, 1);
    let mut st = FeedStack::new(&th, l);
    st.push(FeedRowSpec::new("a", "b", 1.0));
    assert_eq!(st.views()[0].alpha, 1.0);
    st.step(1.1);
    assert!(st.is_empty());
}

#[test]
fn long_text_is_cut_with_an_ellipsis_at_the_width() {
    let mut m = Mono;
    let cut = ellipsize_to_width(&mut m, "a very long title indeed", 10.0, 400, 60.0);
    assert!(cut.ends_with('\u{2026}'));
    assert!(m.width(&cut, 10.0, 400) <= 60.0);
    assert_eq!(
        ellipsize_to_width(&mut m, "short", 10.0, 400, 60.0),
        "short"
    );
    let lines = feed_body_lines(
        &mut m,
        "aaa bbb ccc ddd eee fff ggg hhh",
        10.0,
        400,
        40.0,
        2,
    );
    assert_eq!(lines.len(), 2);
    assert!(lines[1].ends_with('\u{2026}'));
    for l in &lines {
        assert!(m.width(l, 10.0, 400) <= 40.0);
    }
}

#[test]
fn image_shifts_the_text_inside_the_row() {
    let th = theme(true);
    let l = layout(&th, 400.0, 400.0, 2);
    assert!(l.text_x(true) > l.text_x(false));
    assert!(l.text_width(true) < l.text_width(false));
    assert!(l.image_side() > 0.0);
}

#[test]
fn paint_draws_rows_and_skips_hidden_ones() {
    let th = theme(true);
    let skin = Skin::new(th);
    let l = layout(&th, 400.0, 400.0, 2);
    let mut st = FeedStack::new(&th, l);
    st.push(FeedRowSpec::new("name", "text", 5.0).image(FeedImage::Initial));
    let mut p = Painter::new(400.0, 400.0);
    feed_stack(&mut p, &skin, &mut Mono, &st.views(), &l);
    let mut q = Painter::new(400.0, 400.0);
    feed_stack(&mut q, &skin, &mut Mono, &[], &l);
    assert!(p.item_count() > q.item_count());
}
