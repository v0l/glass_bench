use glass_bench_core::Color;
use glass_bench_ui::effects::Cmd;
use glass_bench_widgets::{DrawOp, Harness, Id, Look, Query, Responses, Tree};

fn painted(look: Look) -> Vec<DrawOp> {
    let mut h = Harness::new(look, 800.0, 600.0);
    h.settle(&mut |t: &mut Tree, _: &Responses, _: &Query| {
        t.button(Id::new("under"), "Under");
        t.dialog(Id::new("dlg"));
        t.label("Hello");
        t.end();
    });
    h.ui.paint_ops();
    let at = h.ui.dialog_op.expect("a dialog is open");
    h.ui.ops[at..].to_vec()
}

fn veil(ops: &[DrawOp]) -> Color {
    ops.iter()
        .find_map(|o| match o {
            DrawOp::Rect { rect, color, .. } if rect.w >= 800.0 && rect.h >= 600.0 => Some(*color),
            _ => None,
        })
        .expect("a full screen scrim")
}

#[test]
fn a_dialog_scrim_is_ink_at_the_panel_alpha_with_no_blur_by_default() {
    let look = Look::cinema();
    let ops = painted(look);
    assert_eq!(
        veil(&ops),
        look.theme.ink.alpha(look.theme.panel.scrim_alpha)
    );
    assert!(!ops.iter().any(|o| matches!(o, DrawOp::Snapshot)));
}

#[test]
fn a_themed_scrim_takes_its_colour_and_blurs_the_page_under_it() {
    let mut look = Look::cinema();
    look.theme.panel.scrim_color = Some(Color::BLACK);
    look.theme.panel.scrim_alpha = 0.7;
    look.theme.panel.scrim_blur = 1.0;
    let ops = painted(look);
    assert_eq!(veil(&ops), Color::BLACK.alpha(0.7));
    assert!(matches!(ops[0], DrawOp::Snapshot));
    assert!(matches!(
        ops[1],
        DrawOp::Fx(Cmd::Blur { amount, rect, .. }) if amount == 1.0 && rect.w >= 800.0
    ));
    assert!(matches!(ops[2], DrawOp::Rect { .. }));
    assert!(matches!(ops[3], DrawOp::Snapshot));
}

#[test]
fn a_look_without_blur_keeps_the_scrim_colour_only() {
    let mut look = Look::flat();
    look.theme.panel.scrim_blur = 1.0;
    look.quality = glass_bench_paint::Quality::Low;
    let ops = painted(look);
    assert!(!ops.iter().any(|o| matches!(o, DrawOp::Snapshot)));
}
