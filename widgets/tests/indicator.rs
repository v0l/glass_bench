use glass_bench_core::input::{Button, Event, Point};
use glass_bench_widgets::{DrawOp, Harness, Id, Look, Query, Responses, Tree};

const LIST: Id = Id::new("list");
const BAR: Id = Id::new("bar");

fn screen(rows: usize, horizontal: bool) -> impl FnMut(&mut Tree, &Responses, &Query) {
    move |t: &mut Tree, _: &Responses, q: &Query| {
        t.stack();
        let (lo, hi) = q.window(LIST, rows, 60.0);
        t.vlist(LIST, rows, 60.0, (lo, hi));
        for i in lo..hi {
            t.button(LIST.index(i as u32), "row");
        }
        t.end();
        t.scroll_indicator(BAR, LIST, horizontal);
        t.end();
    }
}

fn harness(w: f32, h: f32) -> Harness {
    Harness::new(Look::cinema(), w, h)
}

fn fills(h: &mut Harness) -> usize {
    h.ui.paint_ops();
    h.ui.ops
        .iter()
        .filter(|o| matches!(o, DrawOp::Fx(_)))
        .count()
}

fn alpha(h: &mut Harness) -> Option<f32> {
    h.ui.paint_ops();
    h.ui.ops.iter().find_map(|o| match o {
        DrawOp::PushAlpha(a) => Some(*a),
        _ => None,
    })
}

fn bar_rect(h: &Harness) -> glass_bench_core::Rect {
    h.rect(BAR)
}

fn thumb_of(h: &Harness) -> (f32, f32) {
    let r = bar_rect(h);
    let inset = h.ui.look.theme.list.bar_inset;
    h.ui.indicator(LIST, r.h - inset * 2.0, h.ui.look.theme.list.min_thumb)
        .unwrap()
}

fn press_at(h: &mut Harness, x: f32, y: f32) {
    h.queue.push(Event::PointerMoved(Point { x, y }));
    h.queue.push(Event::PointerButton {
        button: Button::Left,
        down: true,
    });
}

fn release(h: &mut Harness) {
    h.queue.push(Event::PointerButton {
        button: Button::Left,
        down: false,
    });
}

#[test]
fn thumb_sits_at_the_start_then_the_end_of_the_track() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(500, false);
    h.settle(&mut b);
    let (top, len) = thumb_of(&h);
    assert_eq!(top, 0.0);
    h.wheel(100000.0);
    h.run_seconds(2.0, &mut b);
    let (end, len2) = thumb_of(&h);
    let r = bar_rect(&h);
    let track = r.h - h.ui.look.theme.list.bar_inset * 2.0;
    assert_eq!(len, len2);
    assert!((end + len2 - track).abs() < 0.01);
}

#[test]
fn the_thumb_never_shrinks_below_the_minimum() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(100000, false);
    h.settle(&mut b);
    let (_, len) = thumb_of(&h);
    assert_eq!(len, h.ui.look.theme.list.min_thumb);
}

#[test]
fn dragging_the_thumb_moves_the_offset_in_the_content_ratio() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(500, false);
    h.settle(&mut b);
    let r = bar_rect(&h);
    let t = &h.ui.look.theme.list;
    let (top, len) = thumb_of(&h);
    let track = r.h - t.bar_inset * 2.0;
    let x = r.right() - t.bar_inset - t.bar_width * 0.5;
    let y0 = r.y + t.bar_inset + top + len * 0.5;
    press_at(&mut h, x, y0);
    h.step(1.0 / 60.0, &mut b);
    h.move_to(x, y0 + 50.0);
    h.step(1.0 / 60.0, &mut b);
    let max = h.ui.scroller(LIST).unwrap().max();
    let want = 50.0 / (track - len) * max;
    assert!(
        (h.ui.offset(LIST) - want).abs() < 0.5,
        "{}",
        h.ui.offset(LIST)
    );
    assert!(h.response(BAR).dragged || h.response(BAR).pressed);
    release(&mut h);
    h.step(1.0 / 60.0, &mut b);
    assert!((h.ui.offset(LIST) - want).abs() < 0.5);
    assert!(!h.response(LIST.index(0)).clicked);
}

#[test]
fn a_drag_reports_a_changed_offset_on_the_indicator() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(500, false);
    h.settle(&mut b);
    let r = bar_rect(&h);
    let t = &h.ui.look.theme.list;
    let x = r.right() - t.bar_inset - t.bar_width * 0.5;
    let y0 = r.y + t.bar_inset + 5.0;
    press_at(&mut h, x, y0);
    h.step(1.0 / 60.0, &mut b);
    h.move_to(x, y0 + 30.0);
    h.step(1.0 / 60.0, &mut b);
    let resp = h.response(BAR);
    assert!(resp.changed && resp.dragged);
    assert_eq!(resp.value, h.ui.offset(LIST));
}

#[test]
fn clicking_the_track_pages_toward_the_click() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(500, false);
    h.settle(&mut b);
    let r = bar_rect(&h);
    let t = &h.ui.look.theme.list;
    let x = r.right() - t.bar_inset - t.bar_width * 0.5;
    h.tap(x, r.bottom() - 20.0);
    h.run_seconds(2.0, &mut b);
    let page = h.ui.offset(LIST);
    assert!(page > 500.0 && page < 720.0, "{page}");
    h.tap(x, r.y + 10.0);
    h.run_seconds(2.0, &mut b);
    assert!(h.ui.offset(LIST) < 1.0, "{}", h.ui.offset(LIST));
}

#[test]
fn a_click_on_the_thumb_does_not_page() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(500, false);
    h.settle(&mut b);
    let r = bar_rect(&h);
    let t = &h.ui.look.theme.list;
    let x = r.right() - t.bar_inset - t.bar_width * 0.5;
    h.tap(x, r.y + t.bar_inset + 4.0);
    h.run_seconds(1.0, &mut b);
    assert_eq!(h.ui.offset(LIST), 0.0);
}

#[test]
fn hovering_the_indicator_never_scrolls_or_moves_focus() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(500, false);
    h.settle(&mut b);
    let focus = h.focus();
    let r = bar_rect(&h);
    h.move_to(r.right() - 5.0, r.bottom() - 10.0);
    h.run_seconds(1.0, &mut b);
    assert_eq!(h.ui.offset(LIST), 0.0);
    assert_eq!(h.focus(), focus);
}

#[test]
fn the_indicator_fades_after_idle_on_the_frame_clock() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(500, false);
    h.settle(&mut b);
    assert_eq!(alpha(&mut h), Some(1.0));
    let l = h.ui.look.theme.list;
    h.run_seconds(l.bar_hold * 0.5, &mut b);
    assert_eq!(alpha(&mut h), Some(1.0));
    h.run_seconds(l.bar_hold * 0.5 + l.bar_fade * 0.5, &mut b);
    let mid = alpha(&mut h).unwrap();
    assert!(mid > 0.1 && mid < 0.9, "{mid}");
    h.run_seconds(l.bar_fade, &mut b);
    assert_eq!(alpha(&mut h), None);
    h.wheel(3.0);
    h.step(1.0 / 60.0, &mut b);
    assert_eq!(alpha(&mut h), Some(1.0));
}

#[test]
fn reduced_motion_never_fades() {
    let mut look = Look::cinema();
    look.theme.reduced_motion = true;
    let mut h = Harness::new(look, 1280.0, 720.0);
    h.ui.reduced = true;
    let mut b = screen(500, false);
    h.settle(&mut b);
    h.run_seconds(10.0, &mut b);
    assert_eq!(alpha(&mut h), Some(1.0));
    assert!(!h.ui.is_animating());
}

#[test]
fn nothing_is_drawn_when_the_content_fits() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(3, false);
    h.settle(&mut b);
    h.ui.paint_ops();
    assert!(!h.ui.ops.iter().any(|o| matches!(o, DrawOp::PushAlpha(_))));
    let rows = fills(&mut h);
    let mut tall = harness(1280.0, 720.0);
    let mut b2 = screen(500, false);
    tall.settle(&mut b2);
    assert!(fills(&mut tall) > rows);
}

#[test]
fn a_horizontal_indicator_runs_along_the_bottom_edge() {
    let mut h = harness(1280.0, 720.0);
    let mut b = screen(500, true);
    h.settle(&mut b);
    let r = bar_rect(&h);
    assert!(r.w > 1000.0 && r.h < 60.0);
    assert!((r.bottom() - 720.0).abs() < 0.01);
    assert!(alpha(&mut h).is_some());
}

#[test]
fn the_phone_width_uses_a_touch_sized_track() {
    let mut phone = harness(390.0, 844.0);
    let mut b = screen(500, false);
    phone.settle(&mut b);
    let mut tv = harness(1280.0, 720.0);
    let mut b2 = screen(500, false);
    tv.settle(&mut b2);
    assert!(bar_rect(&phone).w >= glass_bench_core::scale::MIN_TOUCH_DP);
    assert!(bar_rect(&phone).w > bar_rect(&tv).w);
}
