use glass_bench_core::Scale;
use glass_bench_core::input::{Event, KeyName, Mods};
use glass_bench_core::nav::NavStack;
use glass_bench_widgets::{Align, DrawOp, FixedMeasure, Id, Look, Query, Responses, Tree, Ui};

fn screen(t: &mut Tree) {
    t.col().align(Align::Start);
    t.button(Id::new("before"), "Before");
    t.field(Id::new("name"), "Name").w(400.0);
    t.end();
}

fn key(k: KeyName) -> Event {
    Event::Key {
        key: k,
        down: true,
        mods: Mods::default(),
        repeat: false,
    }
}

fn lum(c: glass_bench_core::Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

fn frames(ui: &mut Ui, nav: &mut NavStack<u32>, n: usize, first: &[Event]) {
    let mut m = FixedMeasure::default();
    for i in 0..n {
        let ev = if i == 0 { first } else { &[] };
        ui.frame(
            nav,
            ev,
            1.0 / 60.0,
            &mut m,
            &mut |t: &mut Tree, _: &Responses, _: &Query| screen(t),
        );
    }
}

fn ink_of(ui: &Ui, text: &str) -> glass_bench_core::Color {
    ui.ops
        .iter()
        .find_map(|op| match op {
            DrawOp::Text { style, s, .. }
                if &ui.ops_text[s.0 as usize..(s.0 + s.1) as usize] == text =>
            {
                Some(style.color)
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn typed_text_in_a_part_styled_field_stays_paper_on_the_unpainted_surface() {
    let mut theme = glass_bench_ui::Theme::cinema();
    let style = glass_bench_ui::parts::PartStyle {
        size: Some(16.0),
        ..Default::default()
    };
    theme.parts.set("search_field", style);
    let mut ui = Ui::new(
        Look::from_theme(theme),
        Scale {
            factor: 1.0,
            width_dp: 900.0,
            height_dp: 700.0,
        },
    );
    let mut nav = NavStack::new(0u32);
    let mut m = FixedMeasure::default();
    let (field, go) = (Id::new("name"), Id::new("go"));
    let mut frame = |ui: &mut Ui, ev: &[Event]| {
        ui.frame(
            &mut nav,
            ev,
            1.0 / 60.0,
            &mut m,
            &mut |t: &mut Tree, _: &Responses, _: &Query| {
                t.col().align(Align::Start);
                t.row().w(400.0);
                t.search_box(field, go, "Find", "lens");
                t.end();
                t.end();
            },
        );
    };
    for focused in [false, true] {
        if focused {
            ui.set_focus(field);
            frame(&mut ui, &[]);
            frame(&mut ui, &[Event::Text("hi".into())]);
        }
        for _ in 0..30 {
            frame(&mut ui, &[]);
        }
        ui.paint_ops();
        let ink = ink_of(&ui, if focused { "hi" } else { "Find" });
        assert!(
            lum(ink) > 0.3,
            "focused {focused}: text {ink:?} is dark on a dark page"
        );
    }
}

#[test]
fn typed_text_in_a_focused_field_contrasts_with_the_focused_fill() {
    let mut ui = Ui::new(
        Look::cinema(),
        Scale {
            factor: 1.0,
            width_dp: 900.0,
            height_dp: 700.0,
        },
    );
    let mut nav = NavStack::new(0u32);
    frames(&mut ui, &mut nav, 30, &[]);
    frames(&mut ui, &mut nav, 30, &[key(KeyName::Down)]);
    frames(&mut ui, &mut nav, 30, &[Event::Text("hi".into())]);
    assert_eq!(ui.field_text(Id::new("name")), "hi");
    ui.paint_ops();
    let ink = ink_of(&ui, "hi");
    let fill = ui.look.theme.paper;
    assert!(
        (lum(ink) - lum(fill)).abs() > 0.4,
        "text {ink:?} on a focused fill of {fill:?}"
    );
}
