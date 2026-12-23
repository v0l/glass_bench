use glass_bench_core::input::{Event, Ime};
use glass_bench_core::text_field::TextState;
use glass_bench_core::text_focus::KeyboardHint;
use glass_bench_ui::look::Look;
use glass_bench_widgets::harness::Harness;
use glass_bench_widgets::id::Id;
use glass_bench_widgets::response::Responses;
use glass_bench_widgets::tree::Tree;
use glass_bench_widgets::ui::Query;

fn id() -> Id {
    Id::new("address")
}

fn build(t: &mut Tree, _: &Responses, _: &Query) {
    t.field(id(), "Address").keyboard(KeyboardHint::Url);
}

#[test]
fn the_tapped_field_reports_its_hint_and_takes_what_the_keyboard_composed() {
    let mut h = Harness::new(Look::cinema(), 400.0, 300.0);
    h.step(0.016, &mut |_, _, _| {});
    h.step(0.016, &mut build);
    assert_eq!(h.ui.text_input(), None);
    let caret = h.ui.field_geometry(id()).expect("a laid out field").caret;
    h.tap(caret.x, caret.y + caret.h * 0.5);
    h.step(0.016, &mut build);
    h.step(0.016, &mut build);
    assert_eq!(h.ui.text_input().map(|t| t.0), Some(KeyboardHint::Url));

    let typed = TextState {
        text: "\u{65E5}\u{672C}\u{1F600}".into(),
        anchor: 10,
        caret: 10,
        marked: Some((6, 10)),
    };
    h.queue.push(Event::Ime(Ime::Replace(typed.clone())));
    h.step(0.016, &mut build);
    assert_eq!(h.ui.text_input().map(|t| t.1), Some(typed));
}
