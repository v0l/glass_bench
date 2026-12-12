use glass_bench_core::input::{Event, KeyName, Point, TouchPhase};
use glass_bench_widgets::{Harness, Id, Look, Query, Responses, Tree, row_window};

fn list_build(list: Id) -> impl FnMut(&mut Tree, &Responses, &Query) {
    move |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 500, 60.0);
        t.vlist(list, 500, 60.0, (lo, hi));
        for i in lo..hi {
            t.button(list.index(i as u32), "row");
        }
        t.end();
    }
}

#[test]
fn row_window_is_a_pure_function_of_offset_view_and_count() {
    assert_eq!(row_window(0.0, 600.0, 1000, 60.0), (0, 12));
    let (lo, hi) = row_window(6000.0, 600.0, 1000, 60.0);
    assert!(lo <= 99 && (110..=113).contains(&hi));
    assert_eq!(row_window(0.0, 600.0, 5, 60.0), (0, 5));
    assert_eq!(row_window(0.0, 600.0, 0, 60.0), (0, 0));
}

#[test]
fn padding_inside_a_scroll_area_adds_top_clearance_and_end_room() {
    let s = Id::new("s");
    let first = Id::new("first");
    let last = Id::new("last");
    let mut h = Harness::new(Look::cinema(), 600.0, 400.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.scroll(s);
        t.col().pad_xy(
            glass_bench_widgets::Space::None,
            glass_bench_widgets::Space::Lg,
        );
        t.custom(first, 100.0, 100.0);
        for i in 0..20u32 {
            t.custom(Id::new("mid").index(i), 100.0, 100.0);
        }
        t.custom(last, 100.0, 100.0);
        t.end();
        t.end();
    };
    h.settle(&mut build);
    let lg = h.ui.metrics().lg;
    assert!((h.rect(first).y - lg).abs() < 0.5);
    h.wheel(100000.0);
    h.run_seconds(3.0, &mut build);
    let bottom = h.rect(last).y + h.rect(last).h;
    assert!((400.0 - bottom - lg).abs() < 0.5, "{bottom}");
}

#[test]
fn padding_on_a_virtual_list_gives_top_clearance() {
    let list = Id::new("list");
    let mut h = Harness::new(Look::cinema(), 600.0, 400.0);
    let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 100, 60.0);
        t.vlist(list, 100, 60.0, (lo, hi)).pad_xy(
            glass_bench_widgets::Space::None,
            glass_bench_widgets::Space::Lg,
        );
        for i in lo..hi {
            t.button(list.index(i as u32), "row");
        }
        t.end();
    };
    h.settle(&mut build);
    let lg = h.ui.metrics().lg;
    assert!(
        (h.rect(list.index(0)).y - lg).abs() < 0.5,
        "{}",
        h.rect(list.index(0)).y
    );
}

#[test]
fn a_virtual_list_with_padding_can_scroll_its_last_row_clear_of_the_edge() {
    let list = Id::new("list");
    let mut h = Harness::new(Look::cinema(), 600.0, 400.0);
    let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 30, 60.0);
        t.vlist(list, 30, 60.0, (lo, hi)).pad_xy(
            glass_bench_widgets::Space::None,
            glass_bench_widgets::Space::Lg,
        );
        for i in lo..hi {
            t.button(list.index(i as u32), "row");
        }
        t.end();
    };
    h.settle(&mut build);
    let lg = h.ui.metrics().lg;
    h.wheel(100000.0);
    h.run_seconds(3.0, &mut build);
    let r = h.rect(list.index(29));
    assert!((400.0 - (r.y + r.h) - lg).abs() < 1.0, "{}", r.y + r.h);
}

#[test]
fn a_100000_row_list_puts_its_last_row_on_the_anchor_line_with_end_anchor() {
    let list = Id::new("list");
    let centre_of_last = |end_anchor: bool| {
        let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
        let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
            let (lo, hi) = q.window(list, 100000, 60.0);
            t.vlist(list, 100000, 60.0, (lo, hi));
            for i in lo..hi {
                t.button(list.index(i as u32), "row");
            }
            t.end();
        };
        h.ui.set_end_anchor(list, end_anchor);
        h.settle(&mut build);
        h.ui.focus_row(list, 99999, 60.0);
        h.run_seconds(3.0, &mut build);
        let r = h.rect(list.index(99999));
        (r.y + r.h * 0.5) / 720.0
    };
    let anchor = Look::cinema().theme.spacing.scroll_anchor;
    let with = centre_of_last(true);
    assert!((with - anchor).abs() < 0.01, "{with}");
    assert!(centre_of_last(false) > anchor + 0.05);
}

#[test]
fn follow_focus_anchor_is_a_theme_fraction() {
    let list = Id::new("list");
    let offset_with = |anchor: f32| {
        let mut look = Look::cinema();
        look.theme.spacing.scroll_anchor = anchor;
        let mut h = Harness::new(look, 1280.0, 720.0);
        let mut build = list_build(list);
        h.settle(&mut build);
        h.ui.focus_row(list, 100, 60.0);
        h.run_seconds(2.0, &mut build);
        let r = h.rect(list.index(100));
        (r.y + r.h * 0.5) / 720.0
    };
    let low = offset_with(0.2);
    let high = offset_with(0.6);
    assert!((low - 0.2).abs() < 0.05, "{low}");
    assert!((high - 0.6).abs() < 0.05, "{high}");
}

#[test]
fn scroll_indicator_geometry_tracks_the_offset() {
    let list = Id::new("list");
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut build = list_build(list);
    h.settle(&mut build);
    let (top, len) = h.ui.indicator(list, 600.0, 24.0).unwrap();
    assert_eq!(top, 0.0);
    assert!((24.0..600.0).contains(&len));
    h.wheel(40.0);
    h.settle(&mut build);
    let (moved, _) = h.ui.indicator(list, 600.0, 24.0).unwrap();
    assert!(moved > top);
    assert!(h.ui.indicator(Id::new("none"), 600.0, 24.0).is_none());
}

#[test]
fn a_touch_flow_drag_scrolls_and_never_activates_or_presses_keys() {
    let list = Id::new("list");
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut build = list_build(list);
    h.settle(&mut build);
    let focus = h.focus();
    let r = h.rect(list.index(3));
    let x = r.x + 20.0;
    let mut y = r.y + 20.0;
    h.queue.push(Event::Touch {
        id: 1,
        phase: TouchPhase::Started,
        at: Point { x, y },
    });
    h.step(0.016, &mut build);
    for _ in 0..10 {
        y -= 30.0;
        h.queue.push(Event::Touch {
            id: 1,
            phase: TouchPhase::Moved,
            at: Point { x, y },
        });
        h.step(0.016, &mut build);
    }
    h.queue.push(Event::Touch {
        id: 1,
        phase: TouchPhase::Ended,
        at: Point { x, y },
    });
    h.step(0.016, &mut build);
    for i in 0..30 {
        assert!(!h.response(list.index(i)).acted(), "row {i} acted");
    }
    assert!(h.ui.offset(list) > 100.0);
    assert_eq!(h.focus(), focus);
    let _ = KeyName::Enter;
}
