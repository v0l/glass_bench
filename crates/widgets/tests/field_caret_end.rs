use std::sync::Arc;

use glasswork_core::Scale;
use glasswork_core::input::{Event, KeyName, Mods};
use glasswork_core::nav::NavStack;
use glasswork_paint::{Item, Painter};
use glasswork_render::{Gpu, Renderer};
use glasswork_ui::parts::PartStyle;
use glasswork_widgets::{Align, Id, Look, Query, Responses, Tree, Ui};

const TEXTS: [&str; 7] = [
    "hello there, this is a message",
    "trailing spaces   ",
    "  leading spaces",
    "hi 😀🚀 👨‍👩‍👧 ok",
    "gm :pepe: :catJAM:",
    "漢字テキスト ＷＩＤＥ",
    "a long message that goes on and on well past the right edge of the field so that it scrolls",
];

fn step(ui: &mut Ui, nav: &mut NavStack<u32>, r: &mut Renderer, rows: u32, events: &[Event]) {
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col().align(Align::Start);
        t.button(Id::new("before"), "Before");
        let plain = t.field(Id::new("plain"), "Name").w(300.0);
        if rows > 0 {
            plain.multiline(rows);
        }
        let dressed = t
            .field(Id::new("dressed"), "Name")
            .part("dressed_field")
            .w(300.0);
        if rows > 0 {
            dressed.multiline(rows);
        }
        t.end();
    };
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

fn gap(r: &mut Renderer, name: &str, factor: f32, rows: u32, typed: &str) -> f32 {
    let mut theme = Look::cinema().theme;
    theme.parts.set(
        "dressed_field",
        PartStyle {
            size: Some(18.0),
            height: Some(if rows > 0 { 90.0 } else { 27.0 }),
            weight: Some(700),
            tracking: Some(0.05),
            ..PartStyle::default()
        },
    );
    let mut ui = Ui::new(
        Look::from_theme(theme),
        Scale {
            factor,
            width_dp: 900.0,
            height_dp: 700.0,
        },
    );
    let mut nav = NavStack::new(0u32);
    let id = Id::new(name);
    for _ in 0..4 {
        step(&mut ui, &mut nav, r, rows, &[]);
    }
    ui.set_focus(id);
    step(&mut ui, &mut nav, r, rows, &[]);
    step(&mut ui, &mut nav, r, rows, &[key(KeyName::Enter)]);
    step(&mut ui, &mut nav, r, rows, &[Event::Text(typed.into())]);
    for _ in 0..3 {
        step(&mut ui, &mut nav, r, rows, &[]);
    }
    assert_eq!(ui.field_text(id), typed);
    let caret = ui.field_geometry(id).unwrap().caret;
    let mut p = Painter::new(900.0, 700.0);
    ui.paint(&mut p);
    let line = p
        .items
        .iter()
        .rev()
        .find_map(|i| match i {
            Item::Text(t) if !t.text.is_empty() && typed.contains(&t.text) => Some(t),
            _ => None,
        })
        .expect("the typed text is drawn");
    let end = line.x / factor + r.measure_text(&line.text, &line.style).width;
    caret.x - end
}

#[test]
fn the_caret_sits_at_the_end_of_the_drawn_text() {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    let mut off = Vec::new();
    for name in ["plain", "dressed"] {
        for factor in [1.0, 1.25, 2.0, 2.625] {
            for rows in [0, 3] {
                for typed in TEXTS {
                    let d = gap(&mut r, name, factor, rows, typed);
                    if d.abs() > 0.05 {
                        off.push(format!("{name} x{factor} rows {rows} {typed:?}: {d}"));
                    }
                }
            }
        }
    }
    assert!(off.is_empty(), "{} off:\n{}", off.len(), off.join("\n"));
}
