use std::sync::Arc;

use glass_bench_core::Scale;
use glass_bench_core::input::{Event, KeyName, Mods};
use glass_bench_core::nav::NavStack;
use glass_bench_render::{Gpu, Renderer};
use glass_bench_widgets::{Align, Id, Look, Measurer, Query, Responses, Tree, Ui};

fn field_screen(t: &mut Tree) {
    t.col().align(Align::Start);
    t.button(Id::new("before"), "Before");
    t.field(Id::new("name"), "Name").w(400.0);
    t.end();
}

fn step(ui: &mut Ui, nav: &mut NavStack<u32>, r: &mut Renderer, events: &[Event]) {
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| field_screen(t);
    ui.frame(nav, events, 1.0 / 60.0, r, &mut build);
}

fn key(k: KeyName) -> Event {
    Event::Key {
        key: k,
        down: true,
        mods: Mods::default(),
        repeat: false,
    }
}

#[test]
fn a_space_typed_in_a_widgets_field_moves_the_caret_with_the_real_text_engine() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let mut ui = Ui::new(
        Look::cinema(),
        Scale {
            factor: 1.0,
            width_dp: 900.0,
            height_dp: 700.0,
        },
    );
    let mut nav = NavStack::new(0u32);
    let id = Id::new("name");
    for _ in 0..4 {
        step(&mut ui, &mut nav, &mut r, &[]);
    }
    step(&mut ui, &mut nav, &mut r, &[key(KeyName::Down)]);
    step(&mut ui, &mut nav, &mut r, &[key(KeyName::Enter)]);
    step(&mut ui, &mut nav, &mut r, &[Event::Text("a".into())]);
    let a = ui.field_geometry(id).unwrap().caret.x;
    step(&mut ui, &mut nav, &mut r, &[Event::Text(" ".into())]);
    let b = ui.field_geometry(id).unwrap().caret.x;
    step(&mut ui, &mut nav, &mut r, &[Event::Text("  ".into())]);
    let c = ui.field_geometry(id).unwrap().caret.x;
    assert_eq!(ui.field_text(id), "a   ");
    let adv = r.measure_editing("a b", 20.0, 500) - r.measure_editing("ab", 20.0, 500);
    assert!(adv > 1.0);
    assert!(b > a + 1.0, "{a} {b}");
    assert!((c - b - 2.0 * (b - a)).abs() < 0.05, "{a} {b} {c}");
}
