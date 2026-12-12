use glass_bench_core::input::KeyName;
use glass_bench_render::Quality;
use glass_bench_widgets::{
    Align, Cmd, DrawOp, Harness, Id, Look, Query, Responses, Role, Space, Surface, Tree,
};

fn screen(t: &mut Tree) {
    t.col().gap(Space::Md).pad(Space::Lg).align(Align::Stretch);
    t.label("Title").role(Role::Title);
    t.panel().gap(Space::Sm);
    t.list_row(Id::new("row"));
    t.label("Autoplay").flex(1.0);
    t.toggle(Id::new("toggle"), true);
    t.end();
    t.segmented(Id::new("seg"), "Low\nMid\nHigh", 1);
    t.slider(Id::new("vol"), 0.5, 0.0, 1.0, 0.1).w(200.0);
    t.field(Id::new("field"), "Name");
    t.end();
    t.grid(2).gap(Space::Sm);
    for i in 0..4u32 {
        t.card(Id::new("card").index(i)).h(60.0);
        t.label("Card");
        t.end();
    }
    t.end();
    t.end();
}

fn run(look: Look) -> Harness {
    let mut h = Harness::new(look, 900.0, 700.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| screen(t);
    h.settle(&mut build);
    h.ui.paint_ops();
    h
}

fn blur_count(h: &Harness) -> usize {
    h.ui.ops
        .iter()
        .filter(|o| matches!(o, DrawOp::Fx(Cmd::Blur { .. })))
        .count()
}

fn text_count(h: &Harness) -> usize {
    h.ui.ops
        .iter()
        .filter(|o| matches!(o, DrawOp::Text { .. }))
        .count()
}

#[test]
fn same_screen_under_two_looks_has_identical_layout_and_different_effects() {
    let a = run(Look::cinema());
    let b = run(Look::flat());
    let rects = |h: &Harness| h.ui.tree.nodes.iter().map(|n| n.rect).collect::<Vec<_>>();
    assert_eq!(rects(&a), rects(&b));
    assert_eq!(a.ui.tree.nodes.len(), b.ui.tree.nodes.len());
    assert!(blur_count(&a) > 0);
    assert_eq!(blur_count(&b), 0);
    assert_ne!(a.ui.ops, b.ui.ops);
}

#[test]
fn responses_are_identical_under_two_looks() {
    let go = |look: Look| {
        let mut h = Harness::new(look, 900.0, 700.0);
        let mut build = |t: &mut Tree, _: &Responses, _: &Query| screen(t);
        h.settle(&mut build);
        h.key(KeyName::Down);
        h.step(0.016, &mut build);
        h.key(KeyName::Enter);
        h.step(0.016, &mut build);
        h.ui.responses.iter().copied().collect::<Vec<_>>()
    };
    assert_eq!(go(Look::cinema()), go(Look::neon()));
}

#[test]
fn effects_only_come_from_surface_requests_and_quality_low_drops_blur_keeps_content() {
    let high = run(Look::cinema());
    let low = run(Look::cinema().with_quality(Quality::Low));
    assert!(blur_count(&high) > 0);
    assert_eq!(blur_count(&low), 0);
    assert_eq!(text_count(&high), text_count(&low));
    let fills = |h: &Harness| {
        h.ui.ops
            .iter()
            .filter(|o| matches!(o, DrawOp::Fx(Cmd::Fill { .. })))
            .count()
    };
    assert!(fills(&low) >= 1);
    let passes = |h: &Harness| h.ui.cost.passes();
    assert!(passes(&low) < passes(&high));
}

#[test]
fn a_per_instance_override_changes_one_widget_without_touching_the_rest() {
    use glass_bench_widgets::{Fx, Stack, SurfaceStyle, Tone};
    let flat = SurfaceStyle::new(Stack::new().with(Fx::Fill {
        tone: Tone::Accent,
        a: 1.0,
    }));
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        t.button(Id::new("plain"), "Plain");
        t.button(Id::new("custom"), "Custom").effects(flat);
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    let accent = h.ui.look.theme.accent.alpha(1.0);
    let custom_fills =
        h.ui.ops
            .iter()
            .filter(|o| matches!(o, DrawOp::Fx(Cmd::Fill { color, .. }) if *color == accent))
            .count();
    assert_eq!(custom_fills, 1);
}

#[test]
fn scope_override_applies_to_a_subtree() {
    use glass_bench_widgets::{Fx, Stack, SurfaceStyle, Tone};
    let solid = SurfaceStyle::new(Stack::new().with(Fx::Fill {
        tone: Tone::Ink,
        a: 1.0,
    }));
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        t.push_effects(Surface::Panel, solid);
        t.panel();
        t.label("inside");
        t.end();
        t.pop_effects();
        t.panel();
        t.label("outside");
        t.end();
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    assert_eq!(blur_count(&h), 1);
}

fn focus_weight(h: &Harness, id: Id) -> f32 {
    let n = h.ui.tree.nodes[h.ui.tree.find(id).unwrap() as usize];
    h.ui.weights(&n).focus
}

fn two_buttons(t: &mut Tree) {
    t.col().align(Align::Start);
    t.button(Id::new("a"), "A");
    t.button(Id::new("b"), "B");
    t.end();
}

#[test]
fn a_focused_pill_button_draws_its_label_in_ink() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| two_buttons(t);
    h.settle(&mut build);
    h.run_seconds(1.0, &mut build);
    h.ui.paint_ops();
    let ink = h.ui.look.theme.ink;
    let color_of = |h: &Harness, label: &str| {
        h.ui.ops.iter().find_map(|o| match o {
            DrawOp::Text { style, s, .. }
                if &h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize] == label =>
            {
                Some(style.color)
            }
            _ => None,
        })
    };
    let first = color_of(&h, "A").unwrap();
    let second = color_of(&h, "B").unwrap();
    assert!((first.r - ink.r).abs() < 0.05, "{first:?}");
    assert!(second.r > 0.8, "{second:?}");
}

#[test]
fn focus_stack_interpolates_over_frames_under_the_fake_clock() {
    let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| two_buttons(t);
    h.settle(&mut build);
    h.run_seconds(1.0, &mut build);
    assert_eq!(focus_weight(&h, Id::new("b")), 0.0);
    h.key(KeyName::Down);
    h.step(1.0 / 60.0, &mut build);
    let first = focus_weight(&h, Id::new("b"));
    h.step(1.0 / 60.0, &mut build);
    let second = focus_weight(&h, Id::new("b"));
    assert!(first > 0.0 && first < 1.0, "first {first}");
    assert!(second > first && second < 1.1, "second {second}");
    h.run_seconds(2.0, &mut build);
    assert!((focus_weight(&h, Id::new("b")) - 1.0).abs() < 0.01);
}

#[test]
fn animation_is_frame_rate_independent() {
    let at = |dt: f32, frames: u32| {
        let mut h = Harness::new(Look::cinema(), 900.0, 700.0);
        let mut build = |t: &mut Tree, _: &Responses, _: &Query| two_buttons(t);
        h.settle(&mut build);
        h.run_seconds(1.0, &mut build);
        h.key(KeyName::Down);
        h.step(0.0, &mut build);
        for _ in 0..frames {
            h.step(dt, &mut build);
        }
        focus_weight(&h, Id::new("b"))
    };
    let a = at(1.0 / 30.0, 6);
    let b = at(1.0 / 120.0, 24);
    assert!((a - b).abs() < 0.02, "30 fps {a} vs 120 fps {b}");
}

#[test]
fn reduced_motion_snaps_to_the_target_in_one_frame() {
    let mut look = Look::cinema();
    look.theme.reduced_motion = true;
    let mut h = Harness::new(look, 900.0, 700.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| two_buttons(t);
    h.settle(&mut build);
    h.key(KeyName::Down);
    h.step(1.0 / 60.0, &mut build);
    assert_eq!(focus_weight(&h, Id::new("b")), 1.0);
}
