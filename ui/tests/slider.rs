use glass_bench_core::Rect;
use glass_bench_core::focus::{InputConfig, Jump, Key};
use glass_bench_core::input::{Command, Point};
use glass_bench_core::motion::time;
use glass_bench_render::Painter;
use glass_bench_ui::*;

const SIZES: [(f32, f32); 8] = [
    (1280.0, 720.0),
    (1366.0, 768.0),
    (1920.0, 1080.0),
    (2560.0, 1440.0),
    (3840.0, 2160.0),
    (5120.0, 1440.0),
    (1080.0, 1920.0),
    (1280.0, 800.0),
];

fn narrow() -> (f32, f32) {
    (390.0, 844.0)
}

fn theme() -> Theme {
    Theme::cinema()
}

fn area_for(w: f32) -> Rect {
    let pad = (w * 0.04).min(48.0);
    Rect::new(pad, 100.0, w - pad * 2.0, 56.0)
}

fn percent() -> SliderSpec {
    SliderSpec::new(0.0, 100.0, 10.0)
}

fn press(x: f32, y: f32) -> Command {
    Command::Press {
        at: Point { x, y },
        clicks: 1,
    }
}

fn drag(x: f32, y: f32) -> Command {
    Command::Drag(Point { x, y })
}

fn release(x: f32, y: f32) -> Command {
    Command::Release { at: Point { x, y } }
}

fn mid_y(l: &SliderLayout) -> f32 {
    l.hit.y + l.hit.h * 0.5
}

#[test]
fn snap_rounds_to_the_nearest_step_and_clamps() {
    let s = percent();
    assert_eq!(s.snap(14.9), 10.0);
    assert_eq!(s.snap(15.1), 20.0);
    assert_eq!(s.snap(-30.0), 0.0);
    assert_eq!(s.snap(480.0), 100.0);
}

#[test]
fn half_steps_do_not_accumulate_f32_noise() {
    let s = SliderSpec::new(16.0, 30.0, 0.5);
    let mut v = 16.0;
    for _ in 0..28 {
        v = s.nudge(v, 1);
    }
    assert_eq!(v, 30.0);
    assert_eq!(s.snap(21.74), 21.5);
    assert_eq!(s.snap(21.76), 22.0);
    let tenth = SliderSpec::new(0.0, 1.0, 0.1);
    let mut v = 0.0;
    for _ in 0..3 {
        v = tenth.nudge(v, 1);
    }
    assert_eq!(v, 0.3);
}

#[test]
fn a_max_off_the_grid_is_still_reachable() {
    let s = SliderSpec::new(0.0, 25.0, 10.0);
    assert_eq!(s.nudge(20.0, 1), 25.0);
    assert_eq!(s.nudge(25.0, -1), 20.0);
    assert_eq!(s.snap(24.0), 25.0);
}

#[test]
fn nudge_clamps_at_both_ends() {
    let s = percent();
    assert_eq!(s.nudge(100.0, 1), 100.0);
    assert_eq!(s.nudge(0.0, -3), 0.0);
    assert_eq!(s.nudge(50.0, 3), 80.0);
}

#[test]
fn fraction_and_value_at_round_trip() {
    let s = percent();
    assert_eq!(s.fraction(0.0), 0.0);
    assert_eq!(s.fraction(100.0), 1.0);
    assert_eq!(s.value_at(0.5), 50.0);
    assert_eq!(s.value_at(0.96), 100.0);
    assert_eq!(s.value_at(-1.0), 0.0);
}

#[test]
fn a_degenerate_range_is_safe() {
    let s = SliderSpec::new(5.0, 5.0, 1.0);
    assert_eq!(s.snap(9.0), 5.0);
    assert_eq!(s.fraction(5.0), 0.0);
    assert_eq!(s.nudge(5.0, 1), 5.0);
}

#[test]
fn layout_keeps_the_touch_height_and_the_ring_clear_of_the_label() {
    let t = theme();
    let mut widths: Vec<f32> = SIZES.iter().map(|s| s.0).collect();
    widths.push(narrow().0);
    for w in widths {
        let area = area_for(w);
        let l = slider_layout(&t.slider, area);
        assert!(l.hit.h >= 44.0, "hit height at {w}");
        for f in [0.0, 0.5, 1.0] {
            let ring = l.focus_rect(f);
            assert!(ring.x >= area.x - 0.01, "ring left at {w}");
            assert!(ring.y >= l.hit.y - 0.01 && ring.bottom() <= l.hit.bottom() + 0.01);
            assert!(
                !ring.intersects(&l.label),
                "ring overlaps label at {w} f {f}"
            );
            assert!(ring.right() <= l.label.x, "ring past label at {w}");
        }
        assert!(l.label.right() <= area.right() + 0.01);
        assert!(l.x1 > l.x0, "track has width at {w}");
    }
}

#[test]
fn a_short_area_still_gets_the_minimum_touch_height() {
    let t = theme();
    let l = slider_layout(&t.slider, Rect::new(10.0, 10.0, 300.0, 20.0));
    assert!(l.hit.h >= 44.0);
    assert!((mid_y(&l) - 20.0).abs() < 0.01);
}

#[test]
fn drag_maps_points_to_values_at_the_eight_sizes_and_390() {
    let t = theme();
    let mut sizes: Vec<f32> = SIZES.iter().map(|s| s.0).collect();
    sizes.push(narrow().0);
    for w in sizes {
        let l = slider_layout(&t.slider, area_for(w));
        let mut s = SliderState::new(&t, percent(), 0.0);
        let y = mid_y(&l);
        assert_eq!(s.apply(&press(l.x0, y), &l), None);
        let mid = l.x0 + (l.x1 - l.x0) * 0.5;
        assert_eq!(s.apply(&drag(mid, y + 400.0), &l), Some(50.0));
        assert_eq!(s.apply(&drag(l.x1 + 500.0, y), &l), Some(100.0));
        assert_eq!(s.apply(&drag(l.x0 - 500.0, y), &l), Some(0.0));
        let near = l.x0 + (l.x1 - l.x0) * 0.34;
        assert_eq!(s.apply(&drag(near, y), &l), Some(30.0));
        assert_eq!(s.apply(&release(near, y), &l), None);
        assert!(!s.is_dragging());
        assert_eq!(s.value(), 30.0);
    }
}

#[test]
fn a_click_on_the_track_jumps_to_the_nearest_step() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let mut s = SliderState::new(&t, percent(), 0.0);
    let x = l.x0 + (l.x1 - l.x0) * 0.73;
    assert_eq!(s.apply(&press(x, mid_y(&l)), &l), Some(70.0));
    assert_eq!(s.value(), 70.0);
}

#[test]
fn a_press_outside_the_track_does_nothing_and_the_drag_is_ignored() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let mut s = SliderState::new(&t, percent(), 40.0);
    assert_eq!(s.apply(&press(l.x0, l.hit.y - 80.0), &l), None);
    assert_eq!(s.apply(&drag(l.x1, mid_y(&l)), &l), None);
    assert_eq!(s.apply(&press(l.label.x + 4.0, mid_y(&l)), &l), None);
    assert_eq!(s.value(), 40.0);
}

#[test]
fn an_unchanged_drag_reports_nothing() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let mut s = SliderState::new(&t, percent(), 0.0);
    let y = mid_y(&l);
    s.apply(&press(l.x0 + 1.0, y), &l);
    assert_eq!(s.apply(&drag(l.x0 + 2.0, y), &l), None);
}

#[test]
fn left_and_right_move_one_step_and_clamp() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let mut s = SliderState::new(&t, percent(), 50.0);
    assert_eq!(s.apply(&Command::Key(Key::Right, true), &l), Some(60.0));
    assert_eq!(s.apply(&Command::Key(Key::Left, true), &l), Some(50.0));
    assert_eq!(s.apply(&Command::Key(Key::Left, false), &l), None);
    let mut s = SliderState::new(&t, percent(), 100.0);
    assert_eq!(s.apply(&Command::Key(Key::Right, true), &l), None);
}

#[test]
fn home_and_end_jump_to_the_ends() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let mut s = SliderState::new(&t, percent(), 50.0);
    assert_eq!(s.apply(&Command::Jump(Jump::RowEnd), &l), Some(100.0));
    assert_eq!(s.apply(&Command::Jump(Jump::RowStart), &l), Some(0.0));
    assert_eq!(s.apply(&Command::Jump(Jump::Last), &l), Some(100.0));
    assert_eq!(s.apply(&Command::Jump(Jump::First), &l), Some(0.0));
    assert_eq!(s.apply(&Command::Jump(Jump::PageUp), &l), None);
}

#[test]
fn the_wheel_steps_once_per_notch_over_the_slider_only() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let over = Point {
        x: l.x0 + 20.0,
        y: mid_y(&l),
    };
    let up = Command::Scroll {
        at: over,
        dx: 0.0,
        dy: -80.0,
        touch: false,
    };
    let down = Command::Scroll {
        at: over,
        dx: 0.0,
        dy: 80.0,
        touch: false,
    };
    let mut s = SliderState::new(&t, percent(), 50.0);
    assert_eq!(s.apply(&up, &l), Some(60.0));
    assert_eq!(s.apply(&down, &l), Some(50.0));
    let away = Command::Scroll {
        at: Point { x: 1.0, y: 1.0 },
        dx: 0.0,
        dy: -80.0,
        touch: false,
    };
    assert_eq!(s.apply(&away, &l), None);
}

#[test]
fn a_held_key_repeats_after_the_focus_delay_at_the_focus_interval() {
    let t = theme();
    let cfg = InputConfig::default();
    let mut s = SliderState::new(&t, SliderSpec::new(0.0, 1000.0, 1.0), 0.0);
    s.hold(Key::Right);
    assert_eq!(s.step(cfg.repeat_delay - 0.01), None);
    assert_eq!(s.step(0.011), Some(1.0));
    assert_eq!(s.step(cfg.repeat_interval), Some(2.0));
    s.release();
    assert_eq!(s.step(2.0), None);
    assert_eq!(s.value(), 2.0);
}

#[test]
fn repeat_count_matches_the_delay_interval_and_acceleration_rule() {
    let cfg = InputConfig::default();
    let mut r = Repeater::new(cfg);
    r.start();
    assert_eq!(r.advance(0.34), 0);
    assert_eq!(r.advance(0.011), 1);
    assert_eq!(r.advance(0.64), 8 - 1);
    let tier = cfg.repeat_interval / 2.0;
    assert!((r.interval_after(cfg.repeat_delay + time::CROSSFADE + 0.01) - tier).abs() < 1e-6);
    assert_eq!(r.interval_after(cfg.repeat_delay), cfg.repeat_interval);
}

#[test]
fn repeat_count_does_not_depend_on_the_tick_rate() {
    let cfg = InputConfig::default();
    let count = |dt: f32| {
        let mut r = Repeater::new(cfg);
        r.start();
        let mut total = 0;
        let mut t = 0.0;
        while t < 3.0 - 1e-4 {
            total += r.advance(dt);
            t += dt;
        }
        total
    };
    let slow = count(1.0 / 30.0);
    assert_eq!(slow, count(1.0 / 240.0));
    assert_eq!(slow, count(0.5));
    assert!(slow > 30);
}

#[test]
fn a_stopped_repeater_stays_silent_and_restarts_from_the_delay() {
    let mut r = Repeater::new(InputConfig::default());
    assert_eq!(r.advance(5.0), 0);
    r.start();
    r.advance(1.0);
    r.stop();
    assert_eq!(r.advance(5.0), 0);
    r.start();
    assert_eq!(r.advance(0.3), 0);
}

#[test]
fn the_thumb_glides_with_motion_and_snaps_when_reduced() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let mut s = SliderState::new(&t, percent(), 0.0);
    s.apply(&Command::Jump(Jump::Last), &l);
    assert!(s.thumb_fraction() < 1.0);
    s.step(1.0 / 60.0);
    assert!(s.thumb_fraction() > 0.0 && s.thumb_fraction() < 1.0);
    for _ in 0..240 {
        s.step(1.0 / 60.0);
    }
    assert!((s.thumb_fraction() - 1.0).abs() < 0.001);

    let r = theme().with_reduced_motion(true);
    let mut s = SliderState::new(&r, percent(), 0.0);
    s.apply(&Command::Jump(Jump::Last), &l);
    assert_eq!(s.thumb_fraction(), 1.0);
}

#[test]
fn dragging_keeps_the_thumb_on_the_pointer() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let mut s = SliderState::new(&t, percent(), 0.0);
    let y = mid_y(&l);
    s.apply(&press(l.x0, y), &l);
    s.apply(&drag(l.x0 + (l.x1 - l.x0) * 0.5, y), &l);
    assert_eq!(s.thumb_fraction(), 0.5);
}

#[test]
fn the_same_inputs_give_the_same_state_with_a_fake_clock() {
    let t = theme();
    let l = slider_layout(&t.slider, area_for(1280.0));
    let run = || {
        let mut s = SliderState::new(&t, SliderSpec::new(0.0, 500.0, 1.0), 10.0);
        s.hold(Key::Right);
        let mut seen = Vec::new();
        for _ in 0..180 {
            if let Some(v) = s.step(1.0 / 60.0) {
                seen.push(v);
            }
        }
        s.release();
        s.apply(&press(l.x0 + 40.0, mid_y(&l)), &l);
        (seen, s.value(), s.thumb_fraction())
    };
    assert_eq!(run(), run());
}

#[test]
fn set_value_snaps_and_reports_only_a_change() {
    let t = theme();
    let mut s = SliderState::new(&t, percent(), 33.0);
    assert_eq!(s.value(), 30.0);
    assert_eq!(s.set_value(34.0), None);
    assert_eq!(s.set_value(56.0), Some(60.0));
}

fn stepper_spec() -> SliderSpec {
    SliderSpec::new(16.0, 30.0, 0.5)
}

#[test]
fn stepper_layout_has_touch_sized_buttons_that_do_not_overlap() {
    let t = theme();
    let mut widths: Vec<f32> = SIZES.iter().map(|s| s.0).collect();
    widths.push(narrow().0);
    for w in widths {
        let l = stepper_layout(&t.slider, area_for(w));
        assert!(l.minus.w >= 44.0 && l.minus.h >= 44.0, "minus at {w}");
        assert!(l.plus.w >= 44.0 && l.plus.h >= 44.0, "plus at {w}");
        assert!(!l.minus.intersects(&l.value));
        assert!(!l.plus.intersects(&l.value));
        assert!(!l.minus.intersects(&l.plus));
        assert!(l.bounds.x >= area_for(w).x - 0.01);
        assert!(l.bounds.right() <= area_for(w).right() + 0.01);
    }
}

#[test]
fn a_press_on_plus_or_minus_steps_once() {
    let t = theme();
    let l = stepper_layout(&t.slider, area_for(1280.0));
    let mut s = StepperState::new(&t, stepper_spec(), 20.0);
    let (px, py) = l.plus.center();
    let (mx, my) = l.minus.center();
    assert_eq!(s.apply(&press(px, py), &l), Some(20.5));
    s.apply(&release(px, py), &l);
    assert_eq!(s.apply(&press(mx, my), &l), Some(20.0));
    s.apply(&release(mx, my), &l);
    assert_eq!(s.value(), 20.0);
}

#[test]
fn stepper_keys_and_jumps_follow_the_slider_rules() {
    let t = theme();
    let l = stepper_layout(&t.slider, area_for(1280.0));
    let mut s = StepperState::new(&t, stepper_spec(), 20.0);
    assert_eq!(s.apply(&Command::Key(Key::Right, true), &l), Some(20.5));
    assert_eq!(s.apply(&Command::Key(Key::Left, true), &l), Some(20.0));
    assert_eq!(s.apply(&Command::Jump(Jump::RowEnd), &l), Some(30.0));
    assert_eq!(s.apply(&Command::Key(Key::Right, true), &l), None);
    assert_eq!(s.apply(&Command::Jump(Jump::RowStart), &l), Some(16.0));
}

#[test]
fn a_long_press_on_plus_repeats_and_accelerates_then_stops_on_release() {
    let t = theme();
    let cfg = InputConfig::default();
    let l = stepper_layout(&t.slider, area_for(1280.0));
    let mut s = StepperState::new(&t, SliderSpec::new(0.0, 1000.0, 1.0), 0.0);
    let (x, y) = l.plus.center();
    assert_eq!(s.apply(&press(x, y), &l), Some(1.0));
    assert!(s.is_holding());
    assert_eq!(s.step(cfg.repeat_delay - 0.01), None);
    assert_eq!(s.step(0.011), Some(2.0));
    let before = s.value();
    s.step(1.0);
    let slow_gain = s.value() - before;
    let before = s.value();
    s.step(1.0);
    let fast_gain = s.value() - before;
    assert!(fast_gain > slow_gain, "{fast_gain} vs {slow_gain}");
    s.apply(&release(x, y), &l);
    assert!(!s.is_holding());
    let held = s.value();
    assert_eq!(s.step(3.0), None);
    assert_eq!(s.value(), held);
}

#[test]
fn a_long_press_stops_at_the_end_of_the_range() {
    let t = theme();
    let l = stepper_layout(&t.slider, area_for(1280.0));
    let mut s = StepperState::new(&t, stepper_spec(), 29.0);
    let (x, y) = l.plus.center();
    s.apply(&press(x, y), &l);
    s.step(5.0);
    assert_eq!(s.value(), 30.0);
}

#[test]
fn stepper_replays_identically_with_a_fake_clock() {
    let t = theme();
    let l = stepper_layout(&t.slider, area_for(1280.0));
    let run = || {
        let mut s = StepperState::new(&t, SliderSpec::new(0.0, 1000.0, 1.0), 0.0);
        let (x, y) = l.minus.center();
        s.apply(&press(x, y), &l);
        let mut vals = Vec::new();
        for _ in 0..300 {
            if let Some(v) = s.step(1.0 / 60.0) {
                vals.push(v);
            }
        }
        (vals, s.value())
    };
    assert_eq!(run(), run());
}

#[test]
fn slider_and_stepper_paint_without_overlapping_the_label_text() {
    let t = theme();
    let skin = Skin::new(t);
    let area = area_for(narrow().0);
    let l = slider_layout(&t.slider, area);
    let mut s = SliderState::new(&t, percent(), 100.0);
    s.apply(&Command::Jump(Jump::Last), &l);
    let mut p = Painter::new(390.0, 844.0);
    slider(&mut p, &skin, &l, &s, 1.0, "100%");
    assert_eq!(p.text_runs(), vec!["100%".to_string()]);
    for ring in p.ring_rects() {
        assert!(!ring.intersects(&l.label));
    }
    let sl = stepper_layout(&t.slider, area);
    let st = StepperState::new(&t, stepper_spec(), 21.5);
    let mut p = Painter::new(390.0, 844.0);
    stepper(&mut p, &skin, &sl, &st, 0.0, "21.5");
    assert_eq!(p.text_runs(), vec!["21.5".to_string()]);
}

#[test]
fn the_second_theme_changes_the_slider_look() {
    assert_ne!(Theme::cinema().slider, Theme::daylight().slider,);
}
