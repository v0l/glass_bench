use glasswork_widgets::{Harness, Id, Look, Query, Responses, Tree};

const TARGET: Id = Id::new("target");

fn build(t: &mut Tree, _: &Responses, _: &Query) {
    t.col().id(TARGET).focusable().h(200.0);
    t.end();
}

#[test]
fn the_second_quick_click_in_place_is_a_double_click() {
    let mut h = Harness::new(Look::cinema(), 600.0, 200.0);
    h.settle(&mut build);
    h.move_to(100.0, 100.0);
    h.settle(&mut build);
    let mut seen = Vec::new();
    for _ in 0..2 {
        h.tap(100.0, 100.0);
        h.step(1.0 / 60.0, &mut build);
        let r = h.ui.responses.get(TARGET);
        seen.push((r.clicked, r.double_clicked));
    }
    assert_eq!(seen, [(true, false), (true, true)]);
}
