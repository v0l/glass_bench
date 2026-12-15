use glass_bench_widgets::ui::DrawOp;
use glass_bench_widgets::{Harness, Id, Look, Query, Responses, Tree};

fn ops_for(inset: f32, small_radius: f32) -> Vec<DrawOp> {
    let mut look = Look::cinema();
    look.theme.spacing.control_inset = inset;
    look.theme.spacing.small_radius = small_radius;
    let mut h = Harness::new(look, 400.0, 300.0);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.toggle(Id::new("t"), true);
        t.segmented(Id::new("s"), "A\nB", 0);
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    h.ui.ops.clone()
}

#[test]
fn control_inset_token_moves_toggle_and_segmented() {
    assert_ne!(ops_for(4.0, 3.0), ops_for(10.0, 3.0));
    assert_eq!(ops_for(4.0, 3.0), ops_for(4.0, 3.0));
}

#[test]
fn value_slider_width_follows_the_token() {
    use glass_bench_core::settings::{Category, Row, SettingsModel};
    use glass_bench_widgets::settings::{SettingsScreen, row_id};
    let width = |w: f32| {
        let mut look = Look::cinema();
        look.theme.spacing.value_slider_w = w;
        let mut s = SettingsScreen::new(SettingsModel::new(vec![Category::new(
            "c",
            "C",
            vec![Row::number("n", "Number", 1.0, 0.0, 4.0, 1.0)],
        )]));
        s.open("c");
        let mut h = Harness::new(look, 1280.0, 720.0);
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            s.apply(r);
            let n = s.row_count();
            s.build(t, q.window(s.list, n, 62.0));
        };
        h.settle(&mut build);
        h.rect(row_id("c/n").child("value")).w
    };
    assert!((width(280.0) - 280.0).abs() < 0.5);
    assert!((width(200.0) - 200.0).abs() < 0.5);
}
