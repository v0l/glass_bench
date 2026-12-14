use glass_bench_widgets::{Align, DrawOp, Harness, Look, Query, Responses, Role, Tree};

fn sizes(explicit: Option<f32>) -> (f32, f32) {
    let mut h = Harness::new(Look::cinema(), 900.0, 300.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        let l = t.label("Title").role(Role::Title);
        if let Some(px) = explicit {
            l.text_size(px);
        }
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    let drawn =
        h.ui.ops
            .iter()
            .find_map(|o| match o {
                DrawOp::Text { style, .. } => Some(style.size),
                _ => None,
            })
            .unwrap();
    let laid =
        h.ui.tree
            .nodes
            .iter()
            .find(|n| n.kind == glass_bench_widgets::Kind::Label)
            .unwrap()
            .rect
            .h;
    (drawn, laid)
}

#[test]
fn a_label_can_override_its_role_size_and_the_box_follows() {
    let (role_size, role_h) = sizes(None);
    let (big_size, big_h) = sizes(Some(role_size * 2.0));
    assert_eq!(big_size, role_size * 2.0);
    assert!(big_h > role_h * 1.5);
}

#[test]
fn no_override_keeps_the_role_size() {
    let theme = Look::cinema().theme;
    assert_eq!(sizes(None).0, theme.type_scale.title);
}
