use glass_bench_widgets::{
    Align, Cmd, DrawOp, Harness, Icon, Id, Look, Query, Responses, Space, Tree,
};

fn run(done: usize, current: Option<usize>) -> Harness {
    let mut h = Harness::new(Look::cinema(), 900.0, 300.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start).gap(Space::Sm);
        t.stepper(Id::new("steps"), "Network\nSources\nDone", done, current);
        t.button(Id::new("after"), "After");
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    h
}

fn label_alphas(h: &Harness) -> Vec<(String, f32)> {
    let mut out = Vec::new();
    for o in &h.ui.ops {
        if let DrawOp::Text { style, s, .. } = o {
            let text = &h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize];
            out.push((text.to_string(), style.color.a));
        }
    }
    out
}

fn stepper_fills(h: &Harness) -> usize {
    let node =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.id == Id::new("steps"))
            .unwrap()
            .rect;
    h.ui.ops
        .iter()
        .filter(|o| match o {
            DrawOp::Fx(Cmd::Fill { rect, .. }) => {
                rect.y >= node.y - 0.5 && rect.bottom() <= node.bottom() + 0.5
            }
            _ => false,
        })
        .count()
}

#[test]
fn a_stepper_is_never_focusable_and_never_takes_the_first_focus() {
    let h = run(1, Some(1));
    let node =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.id == Id::new("steps"))
            .unwrap();
    assert!(!node.focusable());
    assert_eq!(h.ui.focus(), Some(Id::new("after")));
}

fn checked_labels(h: &Harness) -> Vec<String> {
    let mut out = Vec::new();
    for pair in h.ui.ops.windows(2) {
        if let [
            DrawOp::Icon {
                rect,
                icon: Icon::Check,
                ..
            },
            DrawOp::Text { x, style, s, .. },
        ] = pair
        {
            assert!(rect.x >= *x && rect.right() < x + style.max_width.unwrap());
            out.push(h.ui.ops_text[s.0 as usize..(s.0 + s.1) as usize].to_string());
        }
    }
    out
}

#[test]
fn done_cells_carry_a_check_the_current_cell_is_bright_and_later_cells_are_dim() {
    let h = run(1, Some(1));
    let l = label_alphas(&h);
    let find = |name: &str| l.iter().find(|(t, _)| t == name).map(|(_, a)| *a);
    assert_eq!(checked_labels(&h), ["Network"], "{l:?}");
    assert!(find("Sources").unwrap() > find("Done").unwrap());
    assert!(find("Network").unwrap() < find("Sources").unwrap());
}

#[test]
fn a_finished_stepper_has_no_active_pill_and_every_cell_is_checked() {
    let h = run(3, None);
    assert_eq!(checked_labels(&h), ["Network", "Sources", "Done"]);
    let with_current = run(1, Some(1));
    assert!(stepper_fills(&with_current) > stepper_fills(&h));
}

#[test]
fn a_stepper_is_as_wide_whatever_its_state() {
    let width = |h: &Harness| {
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.id == Id::new("steps"))
            .unwrap()
            .rect
            .w
    };
    assert_eq!(width(&run(3, None)), width(&run(0, Some(0))));
}
