use glass_bench_widgets::{Harness, Id, Look, Query, Responses, Tree};

const ROW: Id = Id::new("row");

fn focus_alpha_of_fill(h: &Harness) -> f32 {
    use glass_bench_widgets::DrawOp;
    h.ui.ops
        .iter()
        .filter_map(|o| match o {
            DrawOp::Fx(glass_bench_widgets::effects::Cmd::Fill { color, .. }) => Some(color.a),
            _ => None,
        })
        .fold(0.0, f32::max)
}

fn painted(pointer: Option<bool>) -> Harness {
    let mut h = Harness::new(Look::cinema(), 600.0, 200.0);
    h.ui.set_pointer_override(pointer);
    h.ui.set_focus(ROW);
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.list_row(ROW).h(60.0);
        t.label("Row");
        t.end();
    };
    h.settle(&mut build);
    h.ui.paint_ops();
    h
}

#[test]
fn a_pointer_override_makes_a_focused_row_draw_the_hover_fill_not_the_keyboard_fill() {
    let keyboard = painted(Some(false));
    let pointer = painted(Some(true));
    assert!(keyboard.ui.pointer_mode() == false);
    assert!(pointer.ui.pointer_mode());
    assert!(focus_alpha_of_fill(&keyboard) > focus_alpha_of_fill(&pointer) + 0.2);
}

#[test]
fn no_override_follows_the_ui_own_input_device() {
    let h = painted(None);
    assert!(!h.ui.pointer_mode());
}
