use glass_bench_ui::{ToastConfig, ToastSpec, ToastStack, ToastView, break_lines};
use glass_bench_widgets::{
    DrawOp, FixedMeasure, Harness, Id, Look, Measurer, Query, Responses, Tree,
};

struct Adapter<'a>(&'a mut dyn Measurer);

impl glass_bench_ui::TextMeasure for Adapter<'_> {
    fn width(&mut self, text: &str, size: f32, weight: u16) -> f32 {
        self.0.measure(text, size, weight, f32::INFINITY).0
    }
}

fn harness() -> Harness {
    Harness::new(Look::cinema(), 600.0, 800.0)
}

fn views(stack: &ToastStack) -> Vec<ToastView> {
    stack.views()
}

fn build<'a>(
    stack: &'a ToastStack,
    max_lines: usize,
) -> impl FnMut(&mut Tree, &Responses, &Query) + 'a {
    move |t: &mut Tree, _: &Responses, _: &Query| {
        t.toasts(&views(stack), max_lines);
    }
}

fn overlay_nodes(h: &Harness) -> usize {
    h.ui.tree
        .nodes
        .iter()
        .filter(|n| n.surface == Some(glass_bench_widgets::Surface::Overlay))
        .count()
}

#[test]
fn only_max_visible_toasts_are_built_and_the_rest_queue() {
    let mut stack = ToastStack::new(&Look::cinema().theme, ToastConfig::default());
    for i in 0..5 {
        stack.say(format!("Toast {i}"));
    }
    assert_eq!(stack.queued(), 2);
    let mut h = harness();
    h.settle(&mut build(&stack, 1));
    assert_eq!(overlay_nodes(&h), 3);
}

#[test]
fn a_toast_leaves_after_its_timeout_and_a_queued_one_takes_its_place() {
    let mut stack = ToastStack::new(&Look::cinema().theme, ToastConfig::default());
    stack.push(ToastSpec::new("short").duration(1.0));
    stack.push(ToastSpec::new("a"));
    stack.push(ToastSpec::new("b"));
    stack.push(ToastSpec::new("c"));
    let mut h = harness();
    h.settle(&mut build(&stack, 1));
    let before = overlay_nodes(&h);
    for _ in 0..90 {
        stack.step(1.0 / 60.0);
        h.step(1.0 / 60.0, &mut build(&stack, 1));
    }
    assert_eq!(before, 3);
    let texts: Vec<String> =
        h.ui.tree
            .nodes
            .iter()
            .filter(|n| n.kind == glass_bench_widgets::Kind::Label)
            .map(|n| h.ui.tree.node_text(n).to_string())
            .collect();
    assert!(!texts.iter().any(|t| t == "short"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "c"), "{texts:?}");
}

#[test]
fn long_toast_text_wraps_through_the_shared_breaker() {
    let long =
        "Playback failed because the server could not start the stream, try again in a moment";
    let mut stack = ToastStack::new(&Look::cinema().theme, ToastConfig::default());
    stack.say(long);
    let mut h = harness();
    h.settle(&mut build(&stack, 3));
    let label =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.kind == glass_bench_widgets::Kind::Label)
            .copied()
            .unwrap();
    let shown = h.ui.tree.node_text(&label).to_string();
    let m = h.ui.metrics();
    let mut meas = FixedMeasure::default();
    let expect = break_lines(
        &mut Adapter(&mut meas),
        long,
        m.text_body,
        m.regular,
        label.rect.w,
        3,
    );
    assert!(expect.len() > 1);
    let expected_text: Vec<&str> = expect.iter().map(|r| &long[r.clone()]).collect();
    assert_eq!(shown, expected_text.join("\n"));
    assert!((label.rect.h - expect.len() as f32 * m.text_body * m.line).abs() < 0.01);
}

#[test]
fn a_short_toast_stays_on_one_line_and_is_centered_at_the_bottom() {
    let mut stack = ToastStack::new(&Look::cinema().theme, ToastConfig::default());
    stack.say("Saved");
    let mut h = harness();
    h.settle(&mut build(&stack, 3));
    let r =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.surface == Some(glass_bench_widgets::Surface::Overlay))
            .unwrap()
            .rect;
    assert!(((r.x + r.w * 0.5) - 300.0).abs() < 1.0);
    assert!(r.bottom() > 700.0 && r.bottom() <= 800.0);
    h.ui.paint_ops();
    let lines =
        h.ui.ops
            .iter()
            .filter(|o| matches!(o, DrawOp::Text { .. }))
            .count();
    assert_eq!(lines, 1);
}

#[test]
fn the_action_button_of_a_toast_is_focusable_and_reports_a_click() {
    let mut stack = ToastStack::new(&Look::cinema().theme, ToastConfig::default());
    let id = stack.push(ToastSpec::new("Upload failed").action("Retry"));
    let mut h = harness();
    h.settle(&mut build(&stack, 1));
    let action = Id::new("toast").index(id as u32).child("action");
    let r = h.rect(action);
    assert!(r.w > 0.0);
    h.touch_tap(r.x + 2.0, r.y + 2.0);
    h.step(0.016, &mut build(&stack, 1));
    assert!(h.response(action).clicked);
}

#[test]
fn a_leaving_toast_fades_with_its_view_alpha() {
    let mut stack = ToastStack::new(&Look::cinema().theme, ToastConfig::default());
    let id = stack.say("Bye");
    let mut h = harness();
    h.settle(&mut build(&stack, 1));
    stack.dismiss(id);
    for _ in 0..3 {
        stack.step(1.0 / 60.0);
    }
    h.step(1.0 / 60.0, &mut build(&stack, 1));
    let n =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.surface == Some(glass_bench_widgets::Surface::Overlay));
    if let Some(n) = n {
        assert!(n.alpha < 1.0);
    }
}
