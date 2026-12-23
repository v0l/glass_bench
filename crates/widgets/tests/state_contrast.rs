use std::collections::BTreeSet;

use glass_bench_check::{Report, Screen, audit_change, audit_states};
use glass_bench_core::input::{Button, Event};
use glass_bench_core::scale::MIN_TOUCH_DP;
use glass_bench_core::settings::{Category, Row, RowKind, SettingsModel};
use glass_bench_paint::{Painter, Quality};
use glass_bench_render::TextEngine;
use glass_bench_ui::{Icon, Theme};
use glass_bench_widgets::settings::row_id;
use glass_bench_widgets::{
    Harness, Id, Kind, Look, Query, Responses, SettingsScreen, Space, Tree, Ui,
};

const WIDE: (f32, f32) = (1280.0, 720.0);
const PHONE: (f32, f32) = (390.0, 844.0);

fn looks() -> Vec<(String, Look)> {
    let mut out = Vec::new();
    for (name, look) in [
        ("cinema", Look::cinema()),
        ("flat", Look::flat()),
        ("neon", Look::neon()),
        ("daylight", Look::from_theme(Theme::daylight())),
        (
            "high contrast",
            Look::from_theme(Theme::cinema().with_high_contrast(true)),
        ),
    ] {
        for q in Quality::ALL {
            let look = look.with_quality(q);
            out.push((format!("{name} {q:?}"), look));
            out.push((format!("{name} {q:?} glass rows"), look.with_glass_rows()));
        }
    }
    out
}

struct Shot {
    p: Painter,
    screen: Screen,
}

fn shot(ui: &mut Ui, w: f32, h: f32) -> Shot {
    let mut p = Painter::new(w, h);
    let ink = ui.look.theme.ink;
    p.fill(glass_bench_core::Rect::new(0.0, 0.0, w, h), 0.0, ink);
    ui.paint(&mut p);
    let screen = Screen::new(&p, ui.scale)
        .base(ink)
        .quality(ui.look.quality)
        .controls(ui.controls());
    Shot { p, screen }
}

type Build<'a> = &'a mut dyn FnMut(&mut Tree, &Responses, &Query);

fn walk(
    name: &str,
    h: &mut Harness<TextEngine>,
    size: (f32, f32),
    build: Build,
    dirty: &mut Vec<String>,
) {
    let nowhere = Id::new("nowhere");
    let mut text = TextEngine::new(false);
    for pointer in [false, true] {
        h.ui.set_pointer_override(Some(pointer));
        h.settle(build);
        for id in h.focus_order() {
            h.ui.set_focus(id);
            h.run_seconds(0.2, build);
            let lit = shot(&mut h.ui, size.0, size.1);
            h.ui.set_focus(nowhere);
            h.run_seconds(0.2, build);
            let rest = shot(&mut h.ui, size.0, size.1);
            let mut keep = |what: &str, r: Report| {
                if !r.is_clean() {
                    dirty.push(format!("{name} pointer={pointer} {what}: {}", r.message()));
                }
            };
            keep("focused", audit_states(&mut text, &lit.p, &lit.screen));
            keep(
                "focus change",
                audit_change((&rest.p, &rest.screen), (&lit.p, &lit.screen)),
            );
        }
        h.ui.set_pointer_override(None);
    }
    for id in h.focus_order() {
        let (x, y) = h.rect(id).center();
        for down in [false, true] {
            h.ui.set_focus(nowhere);
            h.move_to(x, y);
            if down {
                h.queue.push(Event::PointerButton {
                    button: Button::Left,
                    down: true,
                });
            }
            h.run_seconds(0.2, build);
            let lit = shot(&mut h.ui, size.0, size.1);
            assert!(
                lit.screen.controls.iter().any(|c| c.state.hovered),
                "{name}: the pointer lights nothing at {x},{y}"
            );
            let r = audit_states(&mut text, &lit.p, &lit.screen);
            if !r.is_clean() {
                dirty.push(format!(
                    "{name} pointer=true hover down={down}: {}",
                    r.message()
                ));
            }
            if down {
                h.move_to(-50.0, -50.0);
                h.queue.push(Event::PointerButton {
                    button: Button::Left,
                    down: false,
                });
                h.run_seconds(0.2, build);
            }
        }
    }
}

fn parts(t: &mut Tree) {
    t.col().gap(Space::Sm).pad(Space::Md);
    t.button(Id::new("one"), "One");
    t.button(Id::new("two"), "Two").selected(true);
    t.button(Id::new("three"), "Three");
    t.toggle(Id::new("on"), true);
    t.toggle(Id::new("off"), false);
    t.slider(Id::new("level"), 4.0, 0.0, 10.0, 1.0).w(240.0);
    t.segmented(Id::new("mode"), "Left\nRight", 1).w(260.0);
    t.stepper(Id::new("steps"), "Scan\nPick\nDone", 1, Some(1))
        .w(420.0);
    t.field(Id::new("name"), "Name").w(240.0);
    t.list_row(Id::new("row on")).h(56.0).selected(true);
    t.label("Current row").flex(1.0);
    t.dot();
    t.end();
    t.list_row(Id::new("row off")).h(56.0);
    t.label("Other row").flex(1.0);
    t.toggle(Id::new("row toggle"), true).passive();
    t.end();
    t.card(Id::new("card")).size(200.0, 80.0);
    t.label("Card").flex(1.0);
    t.end();
    t.end();
}
fn interactive_kinds() -> BTreeSet<String> {
    include_str!("../src/tree.rs")
        .lines()
        .filter(|l| l.contains(".focusable()"))
        .filter_map(|l| {
            let from = l.find("Kind::")? + "Kind::".len();
            let name = l[from..].chars().take_while(|c| c.is_alphanumeric());
            Some(name.collect())
        })
        .collect()
}

#[test]
fn every_control_stays_visible_in_every_state_and_look() {
    let mut dirty = Vec::new();
    let mut shown = BTreeSet::new();
    for (name, look) in looks() {
        let size = (900.0, 1000.0);
        let mut h = Harness::new(look, size.0, size.1).measured_by(TextEngine::new(false));
        let mut build = |t: &mut Tree, _: &Responses, _: &Query| parts(t);
        walk(&name, &mut h, size, &mut build, &mut dirty);
        shown.extend(
            h.ui.tree
                .nodes
                .iter()
                .filter(|n| n.focusable())
                .map(|n| format!("{:?}", n.kind)),
        );
    }
    let kinds = interactive_kinds();
    assert!(kinds.contains("Button") && kinds.len() >= 5, "{kinds:?}");
    let missing: Vec<_> = kinds.difference(&shown).collect();
    assert!(missing.is_empty(), "no scene shows {missing:?}");
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}

#[test]
fn an_icon_tab_bar_and_a_dialog_stay_visible_in_every_state() {
    let mut dirty = Vec::new();
    for (name, look) in looks() {
        let size = (700.0, 500.0);
        let mut h = Harness::new(look, size.0, size.1).measured_by(TextEngine::new(false));
        let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
            t.dialog(Id::new("ask"));
            t.panel();
            t.label("Remove this source?");
            t.button(Id::new("keep"), "Keep");
            t.button(Id::new("remove"), "Remove");
            t.segmented(Id::new("tabs"), "Liked\nDone", 1)
                .marks(&[Icon::Like, Icon::Check])
                .w(300.0)
                .h(72.0);
            t.end();
            t.end();
        };
        walk(&name, &mut h, size, &mut build, &mut dirty);
    }
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}

fn every_row() -> Vec<Row> {
    vec![
        Row::heading("heading", "Sound"),
        Row::toggle("on", "Night mode", true).detail("Quieter late"),
        Row::toggle("off", "Reduced motion", false),
        Row::choice("choice", "Size", &["S", "M", "L"], 1),
        Row::number("number", "Volume", 5.0, 0.0, 10.0, 1.0).unit("dB"),
        Row::text("text", "Name", "Den"),
        Row::action("action", "Test sound").value("Ready"),
        Row::link("link", "Updates", vec![Row::toggle("auto", "Auto", true)]),
        Row::info("info", "Version", "1.2"),
        Row::picker("picker", "Language", &["English", "Irish", "French"], 1),
        Row::custom("custom", "Actions"),
    ]
}

fn kind_name(k: &RowKind) -> &'static str {
    match k {
        RowKind::Toggle(_) => "toggle",
        RowKind::Choice { .. } => "choice",
        RowKind::Number { .. } => "number",
        RowKind::Text(_) => "text",
        RowKind::Action => "action",
        RowKind::Link(_) => "link",
        RowKind::Heading => "heading",
        RowKind::Info(_) => "info",
        RowKind::Picker { .. } => "picker",
        RowKind::Custom => "custom",
    }
}

const ROW_KINDS: usize = 10;

fn settings_page(page: Option<&str>, picker: Option<&str>) -> SettingsScreen {
    let model = SettingsModel::new(vec![
        Category::new("sound", "Sound", every_row())
            .icon("s")
            .summary("Speakers"),
        Category::new("video", "Video", vec![Row::toggle("hdr", "HDR", true)]).icon("v"),
    ]);
    let mut s = SettingsScreen::new(model);
    if let Some(p) = page {
        s.open(p);
    }
    s.picker = picker.map(str::to_string);
    s
}

#[test]
fn every_settings_row_kind_shows_its_focus_and_its_value() {
    let kinds: BTreeSet<_> = every_row().iter().map(|r| kind_name(&r.kind)).collect();
    assert_eq!(kinds.len(), ROW_KINDS);
    let mut dirty = Vec::new();
    for (name, look) in looks() {
        for (w, h) in [WIDE, PHONE] {
            for (page, picker) in [
                (None, None),
                (Some("sound"), None),
                (Some("sound"), Some("sound/picker")),
            ] {
                let tall = (w, h.max(2400.0));
                let mut hs = Harness::new(look, tall.0, tall.1).measured_by(TextEngine::new(false));
                let mut s = settings_page(page, picker);
                s.set_columns(w == WIDE.0);
                let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
                    let rows = s.row_count();
                    let win = q.window(s.list_id(), rows, s.pitch());
                    s.build_with(t, win, &mut |t, _, id| {
                        t.row().gap(Space::Sm);
                        t.button(id.index(0), "Edit").h(MIN_TOUCH_DP);
                        t.button(id.index(1), "Test").h(MIN_TOUCH_DP);
                        t.end();
                    });
                };
                let at = format!("{name} {w}x{h} {page:?} {picker:?}");
                walk(&at, &mut hs, tall, &mut build, &mut dirty);
                if page.is_some() && picker.is_none() {
                    let seen = hs.ui.tree.find(row_id("sound/choice"));
                    assert!(seen.is_some(), "{at}: the rows are not on screen");
                }
            }
        }
    }
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}

#[test]
fn a_segmented_row_that_does_not_fit_puts_the_control_under_its_label() {
    for (w, stacks) in [(PHONE.0, true), (700.0, false)] {
        let mut h = Harness::new(Look::cinema(), w, PHONE.1).measured_by(TextEngine::new(false));
        let rows = vec![
            Row::choice("size", "Text size", &["S", "M", "L", "XL"], 1),
            Row::toggle("night", "Night", true),
        ];
        let mut s = SettingsScreen::new(SettingsModel::new(vec![Category::new(
            "look", "Look", rows,
        )]));
        s.open("look");
        let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
            let win = q.window(s.list_id(), s.row_count(), s.pitch());
            s.build(t, win);
        };
        h.settle(&mut build);
        let row = h.rect(row_id("look/size"));
        let control = h.rect(row_id("look/size").child("value"));
        let next = h.rect(row_id("look/night"));
        let label = h.ui.tree.nodes.iter().find(|n| {
            let (at, len) = n.text;
            &h.ui.tree.text[at as usize..(at + len) as usize] == "Text size"
        });
        let label = label.unwrap().rect;
        assert_eq!(control.y >= label.bottom(), stacks, "{w}: {control:?}");
        assert!(control.bottom() <= row.bottom() && control.right() <= row.right());
        assert!(next.y >= row.bottom(), "{w}: {row:?} {next:?}");
    }
}

#[test]
fn a_segment_reads_on_a_highlighted_row() {
    let mut h = Harness::new(Look::cinema().with_glass_rows(), 700.0, 300.0)
        .measured_by(TextEngine::new(false));
    let mut build = |t: &mut Tree, _: &Responses, _: &Query| {
        t.col();
        t.list_row(Id::new("row")).h(60.0);
        t.label("Deinterlace").flex(1.0);
        t.segmented(Id::new("value"), "Off\nAuto", 1).passive();
        t.end();
        t.end();
    };
    h.ui.set_focus(Id::new("row"));
    h.settle(&mut build);
    h.run_seconds(0.3, &mut build);
    let s = shot(&mut h.ui, 700.0, 300.0);
    assert!(
        s.screen
            .controls
            .iter()
            .any(|c| c.label == "Segment Auto" && c.state.active)
    );
    assert!(h.ui.tree.nodes.iter().any(|n| n.kind == Kind::Segmented));
    audit_states(&mut TextEngine::new(false), &s.p, &s.screen).assert_clean();
}
