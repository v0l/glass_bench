use glass_bench_core::Scale;
use glass_bench_core::input::{Button, Event, KeyName, Mods, Point};
use glass_bench_core::nav::NavStack;
use glass_bench_core::text_focus::KeyboardHint;
use glass_bench_widgets::{Align, FixedMeasure, Id, Look, Query, Responses, Tree, Ui};

fn field() -> Id {
    Id::new("key")
}

fn frame(ui: &mut Ui, nav: &mut NavStack<u32>, events: &[Event]) -> bool {
    let mut m = FixedMeasure::default();
    let mut changed = false;
    ui.frame(
        nav,
        events,
        1.0 / 60.0,
        &mut m,
        &mut |t: &mut Tree, r: &Responses, _: &Query| {
            changed |= r.changed(field());
            t.col().align(Align::Start);
            t.field(field(), "nsec1...")
                .keyboard(KeyboardHint::Password)
                .w(400.0);
            t.end();
        },
    );
    changed
}

fn ui() -> (Ui, NavStack<u32>) {
    let mut ui = Ui::new(
        Look::default(),
        Scale {
            factor: 1.0,
            width_dp: 900.0,
            height_dp: 700.0,
        },
    );
    let mut nav = NavStack::new(0u32);
    frame(&mut ui, &mut nav, &[]);
    frame(&mut ui, &mut nav, &[]);
    (ui, nav)
}

fn press(ui: &mut Ui, nav: &mut NavStack<u32>, button: Button) {
    let r = ui.tree.nodes[ui.tree.find(field()).unwrap() as usize].rect;
    let (x, y) = r.center();
    frame(ui, nav, &[Event::PointerMoved(Point { x, y })]);
    frame(ui, nav, &[Event::PointerButton { button, down: true }]);
    frame(
        ui,
        nav,
        &[Event::PointerButton {
            button,
            down: false,
        }],
    );
}

fn ctrl(c: char) -> Event {
    Event::Key {
        key: KeyName::Char(c),
        down: true,
        mods: Mods {
            ctrl: true,
            ..Mods::default()
        },
        repeat: false,
    }
}

#[test]
fn a_middle_click_on_a_field_asks_for_the_primary_selection_and_the_paste_is_seen() {
    let (mut ui, mut nav) = ui();
    press(&mut ui, &mut nav, Button::Middle);
    assert!(ui.want_primary_paste);
    assert!(!ui.want_paste);
    ui.paste("secret\n");
    assert!(!ui.want_primary_paste);
    assert_eq!(ui.field_text(field()), "secret");
    assert!(frame(&mut ui, &mut nav, &[]));
}

#[test]
fn a_password_field_takes_a_paste_and_gives_nothing_to_copy_or_cut() {
    let (mut ui, mut nav) = ui();
    press(&mut ui, &mut nav, Button::Left);
    frame(&mut ui, &mut nav, &[ctrl('v')]);
    assert!(ui.want_paste);
    ui.paste("secret");
    for key in ['c', 'x'] {
        frame(&mut ui, &mut nav, &[ctrl('a')]);
        frame(&mut ui, &mut nav, &[ctrl(key)]);
        assert_eq!(ui.clipboard_out, None, "{key}");
        assert_eq!(ui.field_text(field()), "secret", "{key}");
    }
}
