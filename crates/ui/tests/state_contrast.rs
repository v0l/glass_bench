use std::collections::BTreeSet;
use std::path::Path;

use glass_bench_check::{Control, Screen, audit_change, audit_states};
use glass_bench_core::dialog::Dialog;
use glass_bench_core::input::{Command, Point};
use glass_bench_core::keyboard::{Cell, Keyboard};
use glass_bench_core::settings::{Category, Row, SettingsModel};
use glass_bench_core::text_field::TextField;
use glass_bench_core::{Color, Rect, Scale};
use glass_bench_paint::{Painter, Quality, TextStyle, TextureId};
use glass_bench_render::TextEngine;
use glass_bench_ui::settings_list::SettingsView;
use glass_bench_ui::styling::{Aspect, COMPONENTS};
use glass_bench_ui::*;

const W: f32 = 1280.0;
const H: f32 = 720.0;
const AREA: Rect = Rect::new(60.0, 80.0, 1100.0, 560.0);

struct Case<'a> {
    s: &'a Skin,
    r: &'a mut TextEngine,
    p: &'a mut Painter,
    focus: Option<usize>,
}

impl Case<'_> {
    fn amount(&self, i: usize) -> f32 {
        (self.focus == Some(i)) as u8 as f32
    }

    fn control(&self, i: usize, label: &str, rect: Rect) -> Control {
        Control::new(label, rect).focused(self.focus == Some(i))
    }

    fn label(&mut self, rect: Rect, text: &str, lit: bool) {
        let ink = if lit && !self.s.pointer {
            self.s.theme.ink
        } else {
            self.s.theme.paper
        };
        self.p.text(
            rect.x + 20.0,
            rect.y + 10.0,
            text,
            TextStyle::new(24.0, 600, ink),
        );
    }
}

type Draw = fn(&mut Case) -> Vec<Control>;

fn row(i: usize) -> Rect {
    Rect::new(AREA.x, AREA.y + 110.0 * i as f32, 420.0, 72.0)
}

fn draw_back_pill(c: &mut Case) -> Vec<Control> {
    let scale = Scale::fit(W, H, 720.0, 1280.0);
    let l = back_pill_layout(c.r, c.s, &scale, AREA.x, AREA.y);
    back_pill(c.p, c.s, &l, c.amount(0));
    vec![c.control(0, "Back", l.visual)]
}

fn draw_card(c: &mut Case) -> Vec<Control> {
    let image = CardImage {
        tex: TextureId(9),
        size: (320, 180),
        accent: Color::WHITE,
        fade: 1.0,
    };
    (0..3)
        .map(|i| {
            let rect = Rect::new(AREA.x + 380.0 * i as f32, AREA.y, 300.0, 170.0);
            let art = CardArt {
                title: "Harbour",
                from: Color::new(0.2, 0.3, 0.4, 1.0),
                to: Color::new(0.9, 0.9, 0.9, 1.0),
                image: (i == 1).then_some(image),
                progress: None,
                tag: None,
                tag_fill: None,
                note: None,
            };
            let look = CardLook::new(c.s, c.amount(i));
            card(c.r, c.p, c.s, rect, &art, &look, 0.0, &mut |_, _| {});
            let grown = rect.scale_about_center(c.s.card_growth(c.amount(i)).1);
            c.control(i, &format!("Card {i}"), grown)
        })
        .collect()
}

fn draw_chart(c: &mut Case, kind: ChartKind) -> Vec<Control> {
    let data = ChartData::new(&[12.0, 30.0, 22.0], &["Jan", "Feb", "Mar"]);
    let t = c.s.theme.chart;
    let l = chart_layout(&c.s.theme, kind, &data, AREA);
    let f = c.focus.is_some() as u8 as f32;
    match kind {
        ChartKind::Line => line_chart(c.p, c.s, &l, &data, c.focus, f),
        ChartKind::Bar => bar_chart(c.p, c.s, &l, &data, c.focus, f),
    }
    (0..3)
        .map(|i| {
            let hit = match kind {
                ChartKind::Line => l.focus_rect(i, &t).unwrap(),
                ChartKind::Bar => l.bars[i],
            };
            c.control(i, &format!("Point {i}"), hit)
        })
        .collect()
}

fn draw_line_chart(c: &mut Case) -> Vec<Control> {
    draw_chart(c, ChartKind::Line)
}

fn draw_bar_chart(c: &mut Case) -> Vec<Control> {
    draw_chart(c, ChartKind::Bar)
}

fn draw_pill_focus(c: &mut Case) -> Vec<Control> {
    (0..3)
        .map(|i| {
            let rect = row(i);
            pill_focus(c.p, c.s, rect, 24.0, c.amount(i), 0.1, 20.0);
            c.label(rect, "Pill", c.focus == Some(i));
            c.control(i, &format!("Pill {i}"), rect)
        })
        .collect()
}

fn draw_selected(c: &mut Case) -> Vec<Control> {
    let look = c.s.theme.selected_look(c.s.theme.list.selected_alpha);
    selected_fill(c.p, c.s, row(0), 24.0, look, 1.0);
    pill_focus(c.p, c.s, row(1), 24.0, c.amount(0), 0.1, 20.0);
    c.label(row(1), "Next", c.focus == Some(0));
    vec![
        c.control(0, "Next", row(1)),
        Control::new("Selected", row(0)).active(true),
    ]
}

fn draw_focus_ring(c: &mut Case) -> Vec<Control> {
    (0..2)
        .map(|i| {
            c.p.fill(row(i), 36.0, c.s.theme.paper);
            focus_ring(c.p, c.s, row(i), 36.0, c.amount(i));
            c.control(i, &format!("Ringed {i}"), row(i))
        })
        .collect()
}

fn draw_tab_bar(c: &mut Case) -> Vec<Control> {
    let mut grid =
        glass_bench_core::focus::FocusGrid::new(vec![glass_bench_core::focus::RowSpec::strip(3)]);
    grid.set_focus(0, c.focus.unwrap_or(0));
    let mut anim = FocusAnim::new();
    anim.sync(&grid, true);
    let names = ["Home", "Movies", "Shows"];
    let at = c.focus.map(|_| 0);
    let rects = tab_bar(c.r, c.p, c.s, &names, &anim, at, AREA.x, AREA.y, 1);
    rects
        .iter()
        .enumerate()
        .map(|(i, r)| c.control(i, names[i], *r).active(i == 1))
        .collect()
}

fn draw_button(c: &mut Case) -> Vec<Control> {
    let accent = c.s.theme.accent;
    let h = c.s.theme.spacing.button_height;
    [("Play", true), ("Trailer", false), ("Cast", false)]
        .iter()
        .enumerate()
        .map(|(i, (name, primary))| {
            let (x, y) = (AREA.x + 330.0 * i as f32, AREA.y);
            let f = c.amount(i);
            let w = button(c.r, c.p, c.s, name, x, y, f, None, *primary, accent);
            c.control(i, name, Rect::new(x, y, w, h))
        })
        .collect()
}

fn draw_accent_button(c: &mut Case) -> Vec<Control> {
    (0..2)
        .map(|i| {
            let f = c.amount(i);
            let r = accent_button(c.r, c.p, c.s, "Join", AREA.x, row(i).y, f);
            c.control(i, &format!("Join {i}"), r)
        })
        .collect()
}

fn draw_dialog(c: &mut Case) -> Vec<Control> {
    let mut d = Dialog::confirm("Remove source", "This cannot be undone.", "Remove", "Keep");
    d.set_focus(c.focus.unwrap_or(0));
    let l = dialog_layout(c.r, c.s, &d, Rect::new(0.0, 0.0, W, H));
    dialog(c.p, c.s, &d, &l, c.focus.is_some() as u8 as f32);
    l.buttons
        .iter()
        .enumerate()
        .map(|(i, r)| c.control(i, &d.buttons[i], *r))
        .collect()
}

fn draw_epg(c: &mut Case) -> Vec<Control> {
    (0..3)
        .map(|i| {
            let spec = EpgBlockSpec {
                title: "Morning Show",
                time: "07:00",
                progress: Some(0.5),
                empty: i == 2,
                focused: c.focus == Some(i),
                focus: c.amount(i),
                clip: Rect::new(0.0, 0.0, W, H),
            };
            epg_block(c.p, c.s, row(i), &spec);
            c.control(i, &format!("Programme {i}"), row(i))
        })
        .collect()
}

fn draw_text_input(c: &mut Case) -> Vec<Control> {
    let mut field = TextField::new(40);
    field.set_text("media.local");
    (0..2)
        .map(|i| {
            let l = text_input_layout(&c.s.theme, row(i));
            let state = TextInputState::new(&c.s.theme);
            let f = c.amount(i);
            if i == 0 {
                text_input(c.p, c.s, c.r, &l, &field, &state, f, "Address");
            } else {
                let o = TextInputOptions::default();
                text_input_with(c.p, c.s, c.r, &l, &field, &state, f, "Address", o);
            }
            c.control(i, &format!("Field {i}"), l.bounds)
        })
        .collect()
}

fn board(c: &mut Case, fitted: bool) -> Vec<Control> {
    let mut kb = Keyboard::qwerty(false, "Done");
    kb.shift = true;
    let l = keyboard_layout(&kb, AREA, 96.0, 28.0);
    let shift = l
        .keys
        .iter()
        .position(|k| kb.cell(k.row, k.col) == Some(Cell::Shift))
        .unwrap();
    let last = l.keys.len() - 1;
    let shown = [0, shift, last];
    let focus = c
        .focus
        .map(|i| &l.keys[shown[i]])
        .map(|k| (k.row * 1000 + k.col, 1.0));
    if fitted {
        keyboard_fitted(c.p, c.s, c.r, &kb, &l, focus);
    } else {
        keyboard(c.p, c.s, c.r, &kb, &l, focus);
    }
    let mut out: Vec<Control> = shown
        .iter()
        .enumerate()
        .map(|(i, at)| {
            let k = &l.keys[*at];
            let name = kb.label(kb.cell(k.row, k.col).unwrap());
            c.control(i, &name, k.rect).active(*at == shift)
        })
        .collect();
    let rest = l.keys.iter().enumerate();
    out.extend(
        rest.filter(|(at, _)| !shown.contains(at))
            .map(|(_, k)| Control::new(kb.label(kb.cell(k.row, k.col).unwrap()), k.rect)),
    );
    out
}

fn draw_keyboard(c: &mut Case) -> Vec<Control> {
    board(c, false)
}

fn draw_keyboard_fitted(c: &mut Case) -> Vec<Control> {
    board(c, true)
}

fn keys(c: &mut Case, fitted: bool) -> Vec<Control> {
    [KeyTone::Plain, KeyTone::Primary, KeyTone::Lit]
        .iter()
        .enumerate()
        .map(|(i, tone)| {
            let f = c.amount(i);
            if fitted {
                key_fitted(c.p, c.s, c.r, row(i), "Key", f, *tone);
            } else {
                key(c.p, c.s, c.r, row(i), "Key", f, *tone);
            }
            c.control(i, &format!("{tone:?}"), row(i))
                .active(*tone == KeyTone::Lit)
        })
        .collect()
}

fn draw_key(c: &mut Case) -> Vec<Control> {
    keys(c, false)
}

fn draw_key_fitted(c: &mut Case) -> Vec<Control> {
    keys(c, true)
}

fn list(c: &mut Case, with: bool) -> Vec<Control> {
    let metrics = ListMetrics::new(3, 64.0, 12.0, 0);
    let view = ListView {
        area: AREA,
        metrics,
        columns: &[ColumnWidth::Flex(1.0)],
        focus: c.focus.map(|i| (i, 1.0)),
        selected: Some(1),
        loading: None,
    };
    let s = c.s;
    let mut paint_row = |p: &mut Painter, ctx: &RowCtx| {
        let k = if s.pointer { 0.0 } else { ctx.focus };
        let ink = s.theme.paper.mix(s.theme.ink, k);
        let style = TextStyle::new(24.0, 600, ink);
        p.text(ctx.rect.x + 20.0, ctx.rect.y + 12.0, "Channel", style);
    };
    if with {
        let o = ListViewOptions::default();
        list_view_with(c.p, s, &view, &0.0, o, &mut paint_row);
    } else {
        list_view(c.p, s, &view, &0.0, &mut paint_row);
    }
    (0..3)
        .map(|i| {
            c.control(i, &format!("Channel {i}"), metrics.row_rect(AREA, i, 0.0))
                .active(i == 1)
        })
        .collect()
}

fn draw_list_view(c: &mut Case) -> Vec<Control> {
    list(c, false)
}

fn draw_list_view_with(c: &mut Case) -> Vec<Control> {
    list(c, true)
}

fn draw_room_tile(c: &mut Case) -> Vec<Control> {
    let scale = Scale::fit(W, H, 720.0, 1280.0);
    let spec = RoomTileSpec {
        name: "Kitchen",
        hero: "21",
        lines: &["Window open"],
    };
    (0..2)
        .map(|i| {
            let placed = Rect::new(AREA.x + 320.0 * i as f32, AREA.y, 260.0, 200.0);
            let l = room_tile_layout(c.s, &scale, placed, &spec);
            let look = RoomTileLook {
                focus: c.amount(i),
                lit: i as f32,
                ..RoomTileLook::REST
            };
            room_tile(c.p, c.s, &Quality::High.profile(), &l, &spec, &look);
            c.control(i, &format!("Room {i}"), l.tile)
        })
        .collect()
}

fn segments(c: &mut Case, track: bool, overflow: Overflow) -> Vec<Control> {
    let segs = [
        Segment::new("List").count(3),
        Segment::new("Grid").count(5),
        Segment::new("Map").count(0),
    ];
    let cfg = SegmentedConfig {
        track,
        overflow,
        ..Default::default()
    };
    let m = measure_segments(c.r, c.s, &segs, &cfg);
    let area = Rect::new(AREA.x, AREA.y, AREA.w, 0.0);
    let l = layout_segments(&c.s.theme.segmented, &m, area, &cfg);
    let mut st = SegmentedState::new(&c.s.theme, segs.len(), 1);
    st.sync_focus(c.focus);
    st.fit(&l);
    for _ in 0..240 {
        st.step(1.0 / 60.0);
    }
    segmented_control(c.p, c.s, &segs, &l, &st);
    l.rects
        .iter()
        .enumerate()
        .map(|(i, r)| c.control(i, segs[i].label, *r).active(i == 1))
        .collect()
}

fn draw_segmented(c: &mut Case) -> Vec<Control> {
    segments(c, true, Overflow::Wrap)
}

fn draw_loose_chips(c: &mut Case) -> Vec<Control> {
    segments(c, false, Overflow::Scroll)
}

fn draw_pressed_segment(c: &mut Case) -> Vec<Control> {
    let segs = [Segment::new("List"), Segment::new("Grid")];
    let cfg = SegmentedConfig::default();
    let m = measure_segments(c.r, c.s, &segs, &cfg);
    let l = layout_segments(&c.s.theme.segmented, &m, AREA, &cfg);
    let mut st = SegmentedState::new(&c.s.theme, segs.len(), 1);
    st.fit(&l);
    let (x, y) = l.rects[0].center();
    let at = Point { x, y };
    if c.focus.is_some() {
        st.pointer(&l, &Command::Press { at, clicks: 1 });
    }
    segmented_control(c.p, c.s, &segs, &l, &st);
    vec![Control::new("List", l.rects[0]).pressed(c.focus.is_some())]
}

fn settings(c: &mut Case, area: Rect) -> Vec<Control> {
    let rows = vec![
        Row::toggle("night", "Night mode", true),
        Row::toggle("hdr", "HDR", false),
        Row::choice("size", "Size", &["Small", "Large"], 1),
        Row::link("more", "More", vec![Row::action("go", "Go")]),
    ];
    let count = rows.len();
    let model = SettingsModel::new(vec![
        Category::new("display", "Display", rows),
        Category::new("audio", "Audio", vec![Row::action("test", "Test")]),
    ]);
    let mut v = SettingsView::new(&c.s.theme, model);
    v.open("display");
    v.paint(&mut Painter::new(W, H), c.s, area);
    for _ in 0..c.focus.unwrap_or(0) {
        v.move_focus(glass_bench_core::focus::Key::Down);
    }
    v.step(4.0);
    v.paint(c.p, c.s, area);
    let mut out = Vec::new();
    for (at, _, rect) in v.hits.items() {
        if at >= 10_000 {
            out.push(
                Control::new(format!("Category {}", at - 10_000), rect)
                    .group("category")
                    .active(at == 10_000),
            );
            continue;
        }
        let focused = v.focus() == at;
        out.push(Control::new(format!("Row {at}"), rect).focused(focused));
        if at < 2 {
            let track = toggle_track(&c.s.theme, rect);
            out.push(
                Control::new(format!("Toggle {at}"), track)
                    .group(format!("toggle {at}"))
                    .active(at == 0),
            );
        }
    }
    assert!(out.len() >= count, "{}", out.len());
    out
}

fn draw_settings(c: &mut Case) -> Vec<Control> {
    settings(c, AREA)
}

fn draw_settings_narrow(c: &mut Case) -> Vec<Control> {
    settings(c, Rect::new(16.0, 16.0, 358.0, 640.0))
}

fn draw_slider(c: &mut Case) -> Vec<Control> {
    (0..2)
        .map(|i| {
            let l = slider_layout(&c.s.theme.slider, row(i));
            let st = SliderState::new(&c.s.theme, SliderSpec::new(0.0, 100.0, 10.0), 40.0);
            slider(c.p, c.s, &l, &st, c.amount(i), "40%");
            c.control(i, &format!("Slider {i}"), l.focus_rect(0.4))
        })
        .collect()
}

fn draw_stepper(c: &mut Case) -> Vec<Control> {
    let mut out = Vec::new();
    for i in 0..2 {
        let l = stepper_layout(&c.s.theme.slider, row(i));
        let mut st = StepperState::new(&c.s.theme, SliderSpec::new(0.0, 100.0, 10.0), 40.0);
        let (x, y) = l.plus.center();
        let at = Point { x, y };
        if i == 1 {
            st.apply(&Command::Press { at, clicks: 1 }, &l);
        }
        stepper(c.p, c.s, &l, &st, c.amount(i), "40");
        out.push(c.control(i, &format!("Stepper {i}"), l.bounds));
        for (name, r) in [("minus", l.minus), ("plus", l.plus)] {
            let inner = r.inflate(-c.s.theme.slider.button_inset);
            let held = i == 1 && name == "plus";
            out.push(
                Control::new(format!("{name} {i}"), inner)
                    .group(format!("buttons {i}"))
                    .pressed(held),
            );
        }
    }
    out
}

fn draw_chip(c: &mut Case) -> Vec<Control> {
    let accent = c.s.theme.accent;
    (0..3)
        .map(|i| {
            let state = match (c.focus == Some(i), i) {
                (true, _) => ChipState::Focus,
                (_, 1) => ChipState::Open,
                _ => ChipState::Rest,
            };
            let rect = Rect::new(AREA.x + 200.0 * i as f32, AREA.y, 72.0, 72.0);
            chip(c.p, c.s, rect, state, accent);
            chip_label(c.p, c.s, rect, "CC", 24.0, state);
            c.control(i, &format!("Chip {i}"), rect)
                .active(state == ChipState::Open)
        })
        .collect()
}

fn draw_seek_bar(c: &mut Case) -> Vec<Control> {
    let track = Rect::new(AREA.x, AREA.y, 900.0, 10.0);
    let spec = SeekSpec {
        shown: 0.4,
        marks: &[0.2],
        accent: c.s.theme.accent,
        focus: c.focus.is_some(),
    };
    let knob = seek_bar(c.p, c.s, track, &spec);
    vec![c.control(0, "Position", knob)]
}

const CASES: &[(&str, Draw)] = &[
    ("back_pill::back_pill", draw_back_pill),
    ("card::card", draw_card),
    ("chart::bar_chart", draw_bar_chart),
    ("chart::line_chart", draw_line_chart),
    ("components::accent_button", draw_accent_button),
    ("components::button", draw_button),
    ("components::focus_ring", draw_focus_ring),
    ("components::pill_focus", draw_pill_focus),
    ("components::selected_fill", draw_selected),
    ("components::tab_bar", draw_tab_bar),
    ("dialog::dialog", draw_dialog),
    ("epg::epg_block", draw_epg),
    ("input::text_input", draw_text_input),
    ("input::text_input_with", draw_text_input),
    ("keyboard::key", draw_key),
    ("keyboard::key_fitted", draw_key_fitted),
    ("keyboard::keyboard", draw_keyboard),
    ("keyboard::keyboard_fitted", draw_keyboard_fitted),
    ("list::list_view", draw_list_view),
    ("list::list_view_with", draw_list_view_with),
    ("room_tile::room_tile", draw_room_tile),
    ("segmented::segmented_control", draw_segmented),
    ("segmented::segmented_control", draw_loose_chips),
    ("segmented::segmented_control", draw_pressed_segment),
    ("settings_list::paint", draw_settings),
    ("settings_list::paint", draw_settings_narrow),
    ("slider::slider", draw_slider),
    ("slider::stepper", draw_stepper),
    ("transport::chip", draw_chip),
    ("transport::chip_label", draw_chip),
    ("transport::seek_bar", draw_seek_bar),
];

fn painters_with_a_state() -> BTreeSet<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let module = path.file_stem().unwrap().to_str().unwrap().to_string();
        let src = std::fs::read_to_string(&path).unwrap();
        let body = src.split("#[cfg(test)]").next().unwrap();
        for chunk in body.split("pub fn ").skip(1) {
            let head = chunk.split('{').next().unwrap();
            let reads = |field: &str| chunk.contains(field);
            let stateful = head.contains("focus: f32")
                || head.contains("focus: Option")
                || head.contains("ChipState")
                || head.contains("SegmentedState")
                || reads("spec.focus")
                || reads("look.focus")
                || reads("self.focus;");
            if head.contains("&mut Painter") && stateful {
                let name = head.split(['(', '<']).next().unwrap().trim();
                found.insert(format!("{module}::{name}"));
            }
        }
    }
    let states = [Aspect::Focus, Aspect::Hover, Aspect::Pressed];
    found.extend(
        COMPONENTS
            .iter()
            .filter(|c| c.controls.iter().any(|(a, _)| states.contains(a)))
            .map(|c| c.key()),
    );
    found
}

#[test]
fn every_painter_with_a_state_has_a_case() {
    let cases: BTreeSet<String> = CASES.iter().map(|(k, _)| k.to_string()).collect();
    let wanted = painters_with_a_state();
    let missing: Vec<_> = wanted.difference(&cases).collect();
    assert!(missing.is_empty(), "no state case for {missing:?}");
}

fn skins() -> Vec<(String, Skin)> {
    let mut out = Vec::new();
    for (name, theme) in [
        ("cinema", Theme::cinema()),
        ("daylight", Theme::daylight()),
        ("flat", Look::flat().theme),
        ("contrast", Theme::cinema().with_high_contrast(true)),
    ] {
        for pointer in [false, true] {
            let tag = if pointer { "pointer" } else { "keys" };
            out.push((
                format!("{name} pointer={pointer} {tag}"),
                Skin::new(theme).with_pointer(pointer),
            ));
        }
    }
    out
}

fn frame(draw: Draw, s: &Skin, r: &mut TextEngine, focus: Option<usize>) -> (Painter, Screen) {
    let mut p = Painter::new(W, H);
    p.fill(Rect::new(0.0, 0.0, W, H), 0.0, s.theme.ink);
    let controls = draw(&mut Case {
        s,
        r,
        p: &mut p,
        focus,
    });
    let screen = Screen::new(&p, Scale::fit(W, H, 720.0, 1280.0))
        .base(s.theme.ink)
        .controls(controls);
    (p, screen)
}

#[test]
fn a_keyboard_focused_card_is_lit_by_its_glow_or_a_ring_where_no_glow_is_drawn() {
    let mut r = TextEngine::new(false);
    for theme in [Theme::cinema(), Theme::daylight()] {
        for pointer in [false, true] {
            let s = Skin::new(theme).with_pointer(pointer);
            let (p, screen) = frame(draw_card, &s, &mut r, Some(1));
            let bright = |q: Quality| {
                p.items
                    .iter()
                    .filter(|i| match i {
                        glass_bench_paint::Item::Quad(i, _) => {
                            i.misc[2] == glass_bench_paint::KIND_RING
                                && i.c0[3] > 0.5
                                && i.drawn_by(&q.profile())
                        }
                        _ => false,
                    })
                    .count()
            };
            for q in Quality::ALL {
                let ringed = pointer || !q.profile().glow;
                assert_eq!(bright(q), ringed as usize, "{} {pointer} {q:?}", theme.name);
                for (c, ratio) in screen.clone().quality(q).state_ratios(&p) {
                    if c.state.focused {
                        println!(
                            "{} pointer={pointer} {q:?}: {} {ratio:.2}:1",
                            theme.name, c.label
                        );
                        assert!(ratio >= 3.0);
                    }
                }
            }
        }
    }
}

#[test]
fn every_part_stays_visible_in_every_state_and_theme() {
    let mut r = TextEngine::new(false);
    let mut dirty = Vec::new();
    for (skin, s) in skins() {
        for (name, draw) in CASES {
            let rest = frame(*draw, &s, &mut r, None);
            let stops = (0..3).map(Some).chain([None]);
            for focus in stops {
                let lit = frame(*draw, &s, &mut r, focus);
                let on = lit.1.controls.iter().any(|c| !c.state.is_rest());
                if focus.is_some() && !on {
                    continue;
                }
                for (q, m) in Quality::ALL.iter().flat_map(|q| [(q, true), (q, false)]) {
                    let (a, b) = (rest.1.clone().quality(*q), lit.1.clone().quality(*q));
                    let rep = if m {
                        audit_states(&mut r, &lit.0, &b)
                    } else {
                        audit_change((&rest.0, &a), (&lit.0, &b))
                    };
                    if !rep.is_clean() {
                        dirty.push(format!("{skin} {name}: {q:?} {}", rep.message()));
                    }
                }
            }
        }
    }
    assert!(dirty.is_empty(), "{}", dirty.join("\n"));
}
