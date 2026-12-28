use glass_bench_core::Color;
use glass_bench_core::input::{Event, Point, TouchPhase};
use glass_bench_ui::parts::PartStyle;
use glass_bench_widgets::{Align, DrawOp, Harness, Id, Look, Query, Responses, Tree};

const W: f32 = 390.0;
const H: f32 = 844.0;
const PAGES: usize = 4;
const RED: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const GREY: Color = Color::new(0.5, 0.5, 0.5, 1.0);

fn pager() -> Id {
    Id::new("pager")
}

fn bar() -> Id {
    Id::new("bar")
}

fn harness() -> Harness {
    let mut look = Look::cinema();
    look.theme.parts.set(
        "seek",
        PartStyle {
            height: Some(3.0),
            hit: Some(44.0),
            fill: Some(GREY),
            ..PartStyle::default()
        },
    );
    look.theme.parts.set(
        "seek_done",
        PartStyle {
            fill: Some(RED),
            ..PartStyle::default()
        },
    );
    Harness::new(look, W, H)
}

fn build(t: &mut Tree, _: &Responses, _: &Query) {
    t.scroll(pager()).size(W, H).paged(H);
    t.col().align(Align::Stretch);
    for i in 0..PAGES {
        t.col().h(H).align(Align::Stretch);
        t.spacer();
        let seek = if i == 1 { bar() } else { bar().index(i as u32) };
        t.slider(seek, 0.25, 0.0, 1.0, 0.0).part("seek");
        t.end();
    }
    t.end();
    t.end();
}

fn touch(h: &mut Harness, phase: TouchPhase, x: f32, y: f32) {
    h.queue.push(Event::Touch {
        id: 1,
        phase,
        at: Point { x, y },
    });
    h.step(1.0 / 60.0, &mut build);
}

fn swipe(h: &mut Harness, from: f32, by: f32, moves: usize) {
    touch(h, TouchPhase::Started, 200.0, from);
    for i in 1..=moves {
        touch(
            h,
            TouchPhase::Moved,
            200.0,
            from + by * i as f32 / moves as f32,
        );
    }
    touch(h, TouchPhase::Ended, 200.0, from + by);
}

#[test]
fn a_swipe_follows_the_finger_and_lands_one_page_on() {
    let mut h = harness();
    h.settle(&mut build);
    touch(&mut h, TouchPhase::Started, 200.0, 600.0);
    touch(&mut h, TouchPhase::Moved, 200.0, 500.0);
    assert_eq!(h.ui.offset(pager()), 100.0);
    touch(&mut h, TouchPhase::Moved, 200.0, 400.0);
    touch(&mut h, TouchPhase::Ended, 200.0, 400.0);
    assert!(h.ui.is_animating());
    h.run_seconds(2.0, &mut build);
    assert_eq!((h.ui.page(pager()), h.ui.offset(pager())), (Some(1), H));
    swipe(&mut h, 200.0, 300.0, 4);
    h.run_seconds(2.0, &mut build);
    assert_eq!(h.ui.offset(pager()), 0.0);
}

#[test]
fn a_hard_flick_turns_one_page_only() {
    let mut h = harness();
    h.settle(&mut build);
    swipe(&mut h, 800.0, -700.0, 3);
    h.run_seconds(3.0, &mut build);
    assert_eq!(h.ui.page(pager()), Some(1));
}

#[test]
fn a_wheel_notch_and_a_call_each_turn_a_page() {
    let mut h = harness();
    h.move_to(200.0, 400.0);
    h.settle(&mut build);
    h.wheel(1.0);
    h.run_seconds(2.0, &mut build);
    assert_eq!(h.ui.page(pager()), Some(1));
    assert!(h.ui.page_by(pager(), 1));
    h.run_seconds(2.0, &mut build);
    assert_eq!(h.ui.offset(pager()), 2.0 * H);
}

#[test]
fn a_flat_track_fills_to_its_value_and_seeks_from_edge_to_edge() {
    let mut h = harness();
    h.settle(&mut build);
    h.ui.page_by(pager(), 1);
    h.run_seconds(2.0, &mut build);
    h.ui.paint_ops();
    let track = h.rect(bar());
    assert_eq!((track.w, track.h), (W, 3.0));
    let done = h.ui.ops.iter().find_map(|op| match op {
        DrawOp::Rect { rect, color, .. } if *color == RED && rect.y == track.y => Some(rect.w),
        _ => None,
    });
    assert_eq!(done, Some(W * 0.25));
    touch(&mut h, TouchPhase::Started, 100.0, track.y - 10.0);
    touch(&mut h, TouchPhase::Moved, 300.0, track.y - 10.0);
    let r = h.response(bar());
    assert!(r.changed);
    assert!((r.value - 300.0 / W).abs() < 0.001, "{}", r.value);
    touch(&mut h, TouchPhase::Ended, 300.0, track.y - 10.0);
    h.run_seconds(1.0, &mut build);
    assert_eq!(h.ui.page(pager()), Some(1));
}

#[test]
fn a_scroll_can_be_put_back_where_it_was_before_its_first_frame() {
    let list = Id::new("list");
    let mut rows = |t: &mut Tree, _: &Responses, _: &Query| {
        t.scroll(list).size(W, 400.0);
        t.col();
        for _ in 0..40 {
            t.panel().h(60.0);
            t.end();
        }
        t.end();
        t.end();
    };
    let mut h = harness();
    h.ui.start_scroll(list, 700.0);
    h.settle(&mut rows);
    assert_eq!(h.ui.offset(list), 700.0);
}
