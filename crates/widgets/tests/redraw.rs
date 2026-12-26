use glass_bench_core::input::KeyName;
use glass_bench_widgets::{Harness, Id, Look, Query, Responses, Tree};

const LIST: Id = Id::new("list");
const NAME: Id = Id::new("name");
const GO: Id = Id::new("go");

fn calm(t: &mut Tree, _: &Responses, _: &Query) {
    t.button(GO, "Go");
}

fn with_field(t: &mut Tree, _: &Responses, _: &Query) {
    t.field(NAME, "Name").w(300.0);
}

fn scrolled(t: &mut Tree, _: &Responses, q: &Query) {
    let (lo, hi) = q.window(LIST, 60, 40.0);
    t.vlist(LIST, 60, 40.0, (lo, hi));
    for i in lo..hi {
        t.button(LIST.index(i as u32), "row");
    }
    t.end();
}

fn busy_progress(t: &mut Tree, _: &Responses, _: &Query) {
    t.progress_busy();
}

fn busy_glyph(t: &mut Tree, _: &Responses, _: &Query) {
    t.busy();
}

fn steady(h: &mut Harness, f: &mut dyn FnMut(&mut Tree, &Responses, &Query)) {
    for _ in 0..90 {
        h.step(1.0 / 60.0, f);
    }
}

fn until_quiet(h: &mut Harness, f: &mut dyn FnMut(&mut Tree, &Responses, &Query)) -> u32 {
    for i in 0..600 {
        h.step(1.0 / 60.0, f);
        if !h.ui.needs_redraw() {
            return i + 1;
        }
    }
    600
}

#[test]
fn a_still_screen_settles_and_stops_asking_for_frames() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    steady(&mut h, &mut |t, r, q| calm(t, r, q));
    assert!(!h.ui.needs_redraw());
    steady(&mut h, &mut |t, r, q| calm(t, r, q));
    assert!(!h.ui.needs_redraw());
}

#[test]
fn a_touch_starts_an_animation_and_it_ends() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    steady(&mut h, &mut |t, r, q| calm(t, r, q));
    let r = h.ui.tree.nodes.iter().find(|n| n.id == GO).unwrap().rect;
    h.touch_tap(r.x + r.w * 0.5, r.y + r.h * 0.5);
    h.step(1.0 / 60.0, &mut |t, r, q| calm(t, r, q));
    let quiet = until_quiet(&mut h, &mut |t, r, q| calm(t, r, q));
    assert!(quiet < 600);
    assert!(!h.ui.needs_redraw());
}

#[test]
fn a_moving_list_asks_for_frames_until_it_rests() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    steady(&mut h, &mut |t, r, q| scrolled(t, r, q));
    assert!(!h.ui.needs_redraw());
    h.ui.scroll_to_row(LIST, 10, 40.0);
    assert!(h.ui.scroller(LIST).unwrap().is_moving());
    h.step(1.0 / 60.0, &mut |t, r, q| scrolled(t, r, q));
    assert!(h.ui.needs_redraw());
    let quiet = until_quiet(&mut h, &mut |t, r, q| scrolled(t, r, q));
    assert!(quiet < 600);
    assert!(!h.ui.needs_redraw());
}

#[test]
fn a_scroll_bar_fade_asks_for_frames_for_its_hold_and_fade() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    steady(&mut h, &mut |t, r, q| scrolled(t, r, q));
    assert!(!h.ui.needs_redraw());
    h.key(KeyName::PageDown);
    for _ in 0..3 {
        h.step(1.0 / 60.0, &mut |t, r, q| scrolled(t, r, q));
    }
    let quiet = until_quiet(&mut h, &mut |t, r, q| scrolled(t, r, q));
    assert!(quiet < 600);
    assert!(!h.ui.needs_redraw());
}

#[test]
fn a_focused_field_blinks_and_a_blurred_one_does_not() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    steady(&mut h, &mut |t, r, q| with_field(t, r, q));
    assert!(!h.ui.needs_redraw());
    let r = h.ui.tree.nodes.iter().find(|n| n.id == NAME).unwrap().rect;
    h.touch_tap(r.x + 10.0, r.y + r.h * 0.5);
    steady(&mut h, &mut |t, r, q| with_field(t, r, q));
    assert!(h.ui.needs_redraw());
    h.back();
    steady(&mut h, &mut |t, r, q| with_field(t, r, q));
    assert!(!h.ui.needs_redraw());
}

#[test]
fn busy_marks_keep_asking_for_frames_unless_motion_is_reduced() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    steady(&mut h, &mut |t, r, q| busy_progress(t, r, q));
    assert!(h.ui.needs_redraw());
    let mut g = Harness::new(Look::cinema(), 900.0, 700.0);
    steady(&mut g, &mut |t, r, q| busy_glyph(t, r, q));
    assert!(g.ui.needs_redraw());
    let mut look = Look::cinema();
    look.theme.reduced_motion = true;
    let mut r = Harness::new(look, 900.0, 700.0);
    r.ui.reduced = true;
    steady(&mut r, &mut |t, r, q| busy_progress(t, r, q));
    assert!(!r.ui.needs_redraw());
}
