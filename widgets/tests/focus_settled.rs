use glass_bench_widgets::{Harness, Id, Look, Query, Responses, Tree};

const BTN: Id = Id::new("pill");

fn focus_weight(h: &Harness) -> f32 {
    let n = h.ui.tree.nodes.iter().find(|n| n.id == BTN).unwrap();
    h.ui.weights(n).focus
}

fn first_frame_weight() -> f32 {
    let mut h = Harness::new(Look::cinema(), 400.0, 200.0);
    h.ui.set_focus(BTN);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.button(BTN, "Back");
    };
    h.step(1.0 / 60.0, &mut build);
    focus_weight(&h)
}

fn frames_to_settle() -> u32 {
    let mut h = Harness::new(Look::cinema(), 400.0, 200.0);
    h.ui.set_focus(BTN);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.button(BTN, "Back");
    };
    for f in 1..=240 {
        h.step(1.0 / 60.0, &mut build);
        if focus_weight(&h) > 0.99 {
            return f;
        }
    }
    240
}

#[test]
fn a_button_that_appears_focused_starts_with_its_focus_settled() {
    assert!(first_frame_weight() > 0.99, "{}", first_frame_weight());
}

#[test]
fn a_button_that_appears_focused_settles_on_the_first_frame() {
    assert_eq!(frames_to_settle(), 1, "frames to settle");
}

#[test]
fn focus_moving_onto_a_button_still_eases_in() {
    let mut h = Harness::new(Look::cinema(), 400.0, 200.0);
    let other = Id::new("other");
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.button(other, "Other");
        t.button(BTN, "Back");
    };
    h.ui.set_focus(other);
    for _ in 0..30 {
        h.step(1.0 / 60.0, &mut build);
    }
    h.ui.set_focus(BTN);
    h.step(1.0 / 60.0, &mut build);
    let w = focus_weight(&h);
    assert!(w > 0.0 && w < 0.9, "{w}");
}
