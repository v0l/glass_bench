use glass_bench_core::gestures::{Gesture, Gestures, Pointer, PointerEvent};
use glass_bench_core::input::Point;
use glass_bench_core::nav::NavStack;
use glass_bench_core::scroll::{Axis, FocusVia};
use glass_bench_core::{Rect, Scale};
use glass_bench_render::Painter;
use glass_bench_ui::*;

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 12.0
    }
}

fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

#[test]
fn the_back_pill_meets_the_minimum_touch_target_at_every_scale() {
    let skin = Skin::new(Theme::cinema());
    for (w, h) in [
        (1280.0, 720.0),
        (1920.0, 1080.0),
        (390.0, 844.0),
        (412.0, 900.0),
        (3840.0, 2160.0),
    ] {
        let sc = Scale::fit(w, h, 1080.0, 1500.0);
        let l = back_pill_layout(&mut Fake, &skin, &sc, 20.0, 20.0);
        assert!(l.hit.h * sc.factor >= sc.min_touch() - 1e-3, "{w}x{h}");
        assert!(l.hit.w * sc.factor >= sc.min_touch() - 1e-3, "{w}x{h}");
    }
}

#[test]
fn every_pushed_state_gets_the_pill_unless_it_opts_out() {
    let skin = Skin::new(Theme::cinema());
    let sc = Scale::fit(1280.0, 720.0, 1080.0, 1500.0);
    let mut nav = NavStack::new("home");
    assert!(back_pill_for(&nav, &mut Fake, &skin, &sc, 0.0, 0.0).is_none());
    for s in ["a", "b", "c"] {
        nav.push(s);
        assert!(back_pill_for(&nav, &mut Fake, &skin, &sc, 0.0, 0.0).is_some());
    }
    nav.push_with("quiet", glass_bench_core::nav::BackPill::OptOut);
    assert!(back_pill_for(&nav, &mut Fake, &skin, &sc, 0.0, 0.0).is_none());
}

#[test]
fn the_back_pill_draws_its_label() {
    let skin = Skin::new(Theme::cinema());
    let sc = Scale::fit(1280.0, 720.0, 1080.0, 1500.0);
    let l = back_pill_layout(&mut Fake, &skin, &sc, 10.0, 10.0);
    let mut p = Painter::new(400.0, 200.0);
    back_pill(&mut p, &skin, &l, 0.0);
    assert!(p.text_runs().iter().any(|t| t == BACK_LABEL));
}

fn ctl(axis: Axis) -> ScrollController {
    let mut c = ScrollController::new(&Theme::cinema(), axis);
    c.set_extent(4000.0, 400.0);
    c
}

#[test]
fn a_drag_over_the_view_scrolls_it_and_a_hover_does_not() {
    let sc = Scale::fit(1080.0, 1920.0, 1080.0, 1500.0);
    let mut g = Gestures::new(sc, 1080.0);
    let mut c = ctl(Axis::Vertical);
    let area = Rect::new(0.0, 0.0, 600.0, 400.0);
    let mut taps = 0;
    for e in [
        PointerEvent::Move(pt(100.0, 300.0)),
        PointerEvent::Move(pt(110.0, 320.0)),
    ] {
        for ev in g.handle(e) {
            assert!(!c.gesture(&ev, area));
        }
    }
    assert_eq!(c.scroller().offset(), 0.0);
    for e in [
        PointerEvent::Down(pt(100.0, 300.0), Pointer::Touch),
        PointerEvent::Move(pt(100.0, 250.0)),
        PointerEvent::Move(pt(100.0, 200.0)),
        PointerEvent::Up(pt(100.0, 200.0)),
    ] {
        for ev in g.handle(e) {
            if matches!(ev, Gesture::Tap(_)) {
                taps += 1;
            }
            c.gesture(&ev, area);
        }
    }
    assert!((c.scroller().offset() - 100.0).abs() < 1e-3);
    assert_eq!(taps, 0);
}

fn settle(c: &mut ScrollController) -> f32 {
    for _ in 0..600 {
        c.step(1.0 / 60.0);
        assert!(c.scroller().offset() <= c.scroller().max());
    }
    assert!(!c.is_moving());
    c.scroller().offset()
}

fn swipe(axis: Axis, speed: f32, cancel: bool) -> (f32, f32) {
    let mut g = Gestures::new(Scale::fit(390.0, 844.0, 844.0, 390.0), 390.0);
    let mut c = ctl(axis);
    let area = Rect::new(0.0, 0.0, 390.0, 844.0);
    let at = |d: f32| match axis {
        Axis::Vertical => pt(200.0, 700.0 - d),
        Axis::Horizontal => pt(360.0 - d, 400.0),
    };
    let mut events = vec![PointerEvent::Down(at(0.0), Pointer::Touch)];
    let mut travelled = 0.0;
    for _ in 0..5 {
        travelled += speed / 60.0;
        events.push(PointerEvent::Move(at(travelled)));
    }
    events.push(if cancel {
        PointerEvent::Cancel
    } else {
        PointerEvent::Up(at(travelled))
    });
    for e in events {
        c.step(1.0 / 60.0);
        for ev in g.handle(e) {
            c.gesture(&ev, area);
        }
    }
    let released = c.scroller().offset();
    (released, settle(&mut c))
}

#[test]
fn a_faster_swipe_coasts_further_on_both_axes_and_stops_at_the_end() {
    for axis in [Axis::Vertical, Axis::Horizontal] {
        let coast = |speed| {
            let (released, rest) = swipe(axis, speed, false);
            rest - released
        };
        assert_eq!(coast(120.0), 0.0);
        assert!(coast(900.0) > 0.0);
        assert!(coast(2400.0) > coast(900.0));
    }
    let mut c = ctl(Axis::Horizontal);
    assert!(c.fling(1.0e6));
    assert_eq!(settle(&mut c), 3600.0);
    assert!(!c.fling(1000.0));
    assert!(c.fling(-1.0e6));
    assert_eq!(settle(&mut c), 0.0);
    assert!(!c.fling(f32::NAN));
}

#[test]
fn a_cancelled_drag_does_not_coast() {
    let (released, rest) = swipe(Axis::Vertical, 2400.0, true);
    assert_eq!(released, rest);
}

#[test]
fn the_wheel_only_scrolls_over_the_view() {
    let mut c = ctl(Axis::Vertical);
    let area = Rect::new(0.0, 0.0, 600.0, 400.0);
    let outside = Gesture::Wheel {
        dx: 0.0,
        dy: 80.0,
        at: pt(900.0, 100.0),
    };
    let inside = Gesture::Wheel {
        dx: 0.0,
        dy: 80.0,
        at: pt(100.0, 100.0),
    };
    assert!(!c.gesture(&outside, area));
    assert!(c.gesture(&inside, area));
    assert_eq!(c.scroller().offset(), 80.0);
}

#[test]
fn a_horizontal_view_takes_horizontal_drags_only() {
    let mut c = ctl(Axis::Horizontal);
    let area = Rect::new(0.0, 0.0, 600.0, 400.0);
    let v = Gesture::DragStart {
        at: pt(10.0, 10.0),
        axis: Axis::Vertical,
    };
    let h = Gesture::DragStart {
        at: pt(10.0, 10.0),
        axis: Axis::Horizontal,
    };
    assert!(!c.gesture(&v, area));
    assert!(c.gesture(&h, area));
    assert!(c.captures());
}

#[test]
fn the_same_focus_rule_drives_the_controller_on_both_axes() {
    let mut v = ctl(Axis::Vertical);
    let mut h = ctl(Axis::Horizontal);
    v.focus_item(1000.0, 80.0, FocusVia::Key);
    h.focus_item(1000.0, 80.0, FocusVia::Key);
    for _ in 0..600 {
        v.step(1.0 / 60.0);
        h.step(1.0 / 60.0);
    }
    assert_eq!(v.scroller().offset(), h.scroller().offset());
}

#[test]
fn scroll_view_clips_and_shifts_the_content() {
    let skin = Skin::new(Theme::cinema());
    let mut c = ctl(Axis::Vertical);
    c.scroller_mut()
        .scroll_by(glass_bench_core::scroll::ScrollSource::Wheel, 250.0);
    let area = Rect::new(20.0, 30.0, 300.0, 400.0);
    let mut p = Painter::new(400.0, 500.0);
    let mut seen = None;
    scroll_view(
        &mut p,
        &skin,
        area,
        &c,
        ScrollViewStyle::default(),
        |_, content| {
            seen = Some(content);
        },
    );
    let content = seen.unwrap();
    assert_eq!(content.y, 30.0 - 250.0);
    assert_eq!(content.h, 4000.0);
}

#[test]
fn a_bar_can_be_drawn_over_content_the_app_paints_itself() {
    let skin = Skin::new(Theme::cinema());
    let mut c = ctl(Axis::Vertical);
    c.scroller_mut()
        .scroll_by(glass_bench_core::scroll::ScrollSource::Wheel, 250.0);
    let area = Rect::new(0.0, 0.0, 300.0, 400.0);
    let mut shown = Painter::new(400.0, 500.0);
    scroll_bar(&mut shown, &skin, area, Axis::Vertical, c.scroller(), 1.0);
    let mut hidden = Painter::new(400.0, 500.0);
    scroll_bar(&mut hidden, &skin, area, Axis::Vertical, c.scroller(), 0.0);
    assert!(shown.item_count() > 0);
    assert_eq!(hidden.item_count(), 0);
}

#[test]
fn the_bar_fade_holds_then_fades_with_the_theme_timing() {
    let t = Theme::cinema().list;
    assert_eq!(bar_fade(&t, 0.0), 1.0);
    assert_eq!(bar_fade(&t, t.bar_hold), 1.0);
    let mid = bar_fade(&t, t.bar_hold + t.bar_fade * 0.5);
    assert!(mid > 0.4 && mid < 0.6);
    assert_eq!(bar_fade(&t, t.bar_hold + t.bar_fade * 2.0), 0.0);
}

#[test]
fn edge_fades_draw_a_gradient_at_each_end_of_the_axis() {
    let skin = Skin::new(Theme::cinema());
    let area = Rect::new(0.0, 0.0, 300.0, 400.0);
    let n = |axis| {
        let mut p = Painter::new(400.0, 500.0);
        edge_fades(&mut p, &skin, area, axis, 50.0, 100.0, 28.0);
        p.item_count()
    };
    assert_eq!(n(Axis::Vertical), 2);
    assert_eq!(n(Axis::Horizontal), 2);
}

#[test]
fn the_overscroll_shifts_the_drawn_content_past_the_edge() {
    let skin = Skin::new(Theme::cinema());
    let mut c = ctl(Axis::Vertical);
    c.scroller_mut().drag_start();
    c.scroller_mut().drag_move(-40.0, 0.01);
    let mut y = 0.0;
    scroll_view(
        &mut Painter::new(400.0, 500.0),
        &skin,
        Rect::new(0.0, 0.0, 300.0, 400.0),
        &c,
        ScrollViewStyle::default(),
        |_, content| y = content.y,
    );
    assert!(y > 0.0);
}

#[test]
fn the_list_draws_from_either_scroll_owner() {
    let skin = Skin::new(Theme::cinema());
    let m = ListMetrics::new(100, 30.0, 2.0, 0);
    let area = Rect::new(0.0, 0.0, 400.0, 300.0);
    let cols = [ColumnWidth::Flex(1.0)];
    let view = ListView {
        area,
        metrics: m,
        columns: &cols,
        focus: None,
        selected: None,
        loading: None,
    };
    let mut c = ScrollController::new(&skin.theme, Axis::Vertical);
    c.set_extent(m.content_height(), area.h);
    let mut p = Painter::new(400.0, 300.0);
    let r = list_view(&mut p, &skin, &view, &c, |_, _| {});
    assert_eq!(r.start, 0);
}

#[test]
fn controller_timed_glide_lands_on_target_after_the_duration() {
    use glass_bench_core::scroll::TimedGlide;
    let mut c = ScrollController::new(&Theme::cinema(), Axis::Vertical);
    c.set_extent(5000.0, 400.0);
    c.scroll_to_with(600.0, Some(TimedGlide::ease_out(0.14)));
    for _ in 0..14 {
        c.step(0.01);
        assert!(ScrollOffset::offset(&c) <= 600.0);
    }
    c.step(0.001);
    assert_eq!(ScrollOffset::offset(&c), 600.0);
    assert!(!c.is_moving());
}
