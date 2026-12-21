use glass_bench_widgets::{Harness, Id, Look, Query, Responses, Tree};

fn weights_of(on: bool) -> f32 {
    let mut h = Harness::new(Look::cinema(), 400.0, 300.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col();
        t.button(Id::new("pill"), "Music").selected(on);
        t.end();
    };
    h.settle(&mut build);
    let i = h.ui.tree.find(Id::new("pill")).unwrap();
    let n = h.ui.tree.nodes[i as usize];
    h.ui.weights(&n).active
}

#[test]
fn a_selected_button_gets_the_active_fill_so_its_flipped_text_stays_readable() {
    assert_eq!(weights_of(true), 1.0);
    assert_eq!(weights_of(false), 0.0);
}
