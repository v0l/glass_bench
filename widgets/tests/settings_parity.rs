use glass_bench_core::Rect;
use glass_bench_core::Scale;
use glass_bench_core::focus::Key;
use glass_bench_core::input::KeyName;
use glass_bench_core::settings::{Category, Row, SettingsModel, Value};
use glass_bench_core::text_focus::TextFocus;
use glass_bench_render::Painter;
use glass_bench_ui::{SettingsEvent, SettingsView, Skin, Theme};
use glass_bench_widgets::settings::{PITCH_DP, Page, ROW_DP, SettingsScreen, row_id};
use glass_bench_widgets::{Harness, Look, Query, Responses, SettingsChange, Tree};

fn model() -> SettingsModel {
    SettingsModel::new(vec![
        Category::new(
            "display",
            "Display",
            vec![
                Row::toggle("hdr", "HDR", true),
                Row::choice("mode", "Mode", &["Auto", "4K", "1080p"], 0),
                Row::number("bright", "Brightness", 50.0, 0.0, 100.0, 10.0),
                Row::text("name", "Device name", "Living room"),
                Row::action("reset", "Reset"),
            ],
        ),
        Category::new(
            "audio",
            "Audio",
            vec![Row::choice("out", "Output", &["Speakers", "HDMI"], 0)],
        ),
    ])
}

const W: f32 = 390.0;
const H: f32 = 844.0;

struct Both {
    old: SettingsView,
    text: TextFocus,
    new: SettingsScreen,
    h: Harness,
}

fn dp_size() -> (f32, f32) {
    let sc = Scale::fit(W, H, H, W);
    (sc.width_dp, sc.height_dp)
}

fn both() -> Both {
    let (dw, dh) = dp_size();
    let mut old = SettingsView::new(&Theme::cinema(), model());
    old.open("display");
    let mut p = Painter::new(W, H);
    old.paint(
        &mut p,
        &Skin::new(Theme::cinema()),
        Rect::new(0.0, 0.0, dw, dh),
    );
    let mut new = SettingsScreen::new(model());
    new.open("display");
    let mut h = Harness::new(Look::cinema(), dw, dh);
    h.nav.push(1);
    let mut b = Both {
        old,
        text: TextFocus::new(),
        new,
        h,
    };
    b.frame();
    b
}

impl Both {
    fn frame(&mut self) {
        let list = self.new.list;
        let screen = &mut self.new;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            screen.apply(r);
            let rows = screen.row_count();
            let win = q.window(list, rows, PITCH_DP);
            screen.build(t, win);
        };
        self.h.step(1.0 / 60.0, &mut build);
    }

    fn repaint_old(&mut self) {
        let (dw, dh) = dp_size();
        let mut p = Painter::new(W, H);
        self.old.paint(
            &mut p,
            &Skin::new(Theme::cinema()),
            Rect::new(0.0, 0.0, dw, dh),
        );
    }
}

fn old_row_rects(v: &SettingsView, n: usize) -> Vec<Rect> {
    (0..n).map(|i| v.hits.rect_of(i, 0).unwrap()).collect()
}

#[test]
fn row_rects_match_the_old_part_in_x_width_height_and_pitch() {
    let b = both();
    let old = old_row_rects(&b.old, 5);
    for (i, (path, _)) in b.new.rows().iter().enumerate() {
        let n = b.h.rect(row_id(path));
        let pad = b.h.ui.metrics().md;
        assert!(
            (n.x - old[i].x - pad).abs() < 0.01,
            "x row {i}: {} vs {}",
            n.x,
            old[i].x
        );
        assert!(
            (n.w - (old[i].w - pad * 2.0)).abs() < 0.01,
            "w row {i}: {} vs {}",
            n.w,
            old[i].w
        );
        assert!((n.h - old[i].h).abs() < 0.01, "h row {i}");
        assert!((n.h - ROW_DP).abs() < 0.01);
        if i > 0 {
            let prev = b.h.rect(row_id(&b.new.rows()[i - 1].0));
            assert!(((n.y - prev.y) - PITCH_DP).abs() < 0.01);
            assert!(((old[i].y - old[i - 1].y) - PITCH_DP).abs() < 0.01);
        }
    }
}

#[test]
fn focus_order_equals_the_old_part_entry_order() {
    let b = both();
    let order: Vec<_> =
        b.h.focus_order()
            .into_iter()
            .filter(|id| b.new.rows().iter().any(|(p, _)| row_id(p) == *id))
            .collect();
    let want: Vec<_> = b.new.rows().iter().map(|(p, _)| row_id(p)).collect();
    assert_eq!(order, want);
    assert_eq!(b.old.entries().len(), want.len());
}

#[test]
fn keys_move_focus_down_the_same_rows_and_select_adjusts_the_same_values() {
    let mut b = both();
    assert_eq!(b.h.focus(), Some(row_id("display/hdr")));
    assert_eq!(b.old.focus(), 0);
    for step in 1..5 {
        b.h.key(KeyName::Down);
        b.frame();
        b.old.press(Key::Down, &mut b.text);
        b.repaint_old();
        assert_eq!(b.old.focus(), step);
        let want = b.new.rows()[step].0.clone();
        assert_eq!(b.h.focus(), Some(row_id(&want)), "step {step}");
    }
    b.h.key(KeyName::Up);
    b.frame();
    b.old.press(Key::Up, &mut b.text);
    assert_eq!(b.old.focus(), 3);
    assert_eq!(b.h.focus(), Some(row_id("display/name")));
}

fn drain_new(b: &mut Both) -> Vec<SettingsChange> {
    std::mem::take(&mut b.new.events)
}

fn same(old: &[SettingsEvent], new: &[SettingsChange]) -> bool {
    old.len() == new.len()
        && old.iter().zip(new).all(|(o, n)| match (o, n) {
            (
                SettingsEvent::Changed { path, value },
                SettingsChange::Changed {
                    path: p2,
                    value: v2,
                },
            ) => path == p2 && value == v2,
            (SettingsEvent::Run(a), SettingsChange::Run(b)) => a == b,
            (SettingsEvent::EditText(a), SettingsChange::EditText(b)) => a == b,
            _ => false,
        })
}

#[test]
fn events_for_every_row_kind_equal_the_old_part() {
    let mut b = both();
    let mut table: Vec<(&str, Vec<KeyName>)> = vec![
        ("toggle select", vec![KeyName::Enter]),
        ("choice select", vec![KeyName::Down, KeyName::Enter]),
        ("choice right", vec![KeyName::Right]),
        ("number right", vec![KeyName::Down, KeyName::Right]),
        ("number left", vec![KeyName::Left]),
        ("text select", vec![KeyName::Down, KeyName::Enter]),
        ("action select", vec![KeyName::Down, KeyName::Enter]),
    ];
    for (name, keys) in table.drain(..) {
        for k in keys {
            b.h.key(k);
            b.frame();
            let key = match k {
                KeyName::Enter => Key::Select,
                KeyName::Down => Key::Down,
                KeyName::Right => Key::Right,
                KeyName::Left => Key::Left,
                _ => unreachable!(),
            };
            b.old.press(key, &mut b.text);
            b.repaint_old();
        }
        b.frame();
        let old = b.old.take_events();
        let new = drain_new(&mut b);
        assert!(same(&old, &new), "{name}: old {old:?} new {new:?}");
    }
    assert_eq!(
        b.old.model.row("display/hdr"),
        b.new.model.row("display/hdr")
    );
    assert_eq!(
        b.old.model.row("display/mode"),
        b.new.model.row("display/mode")
    );
    assert_eq!(
        b.old.model.row("display/bright"),
        b.new.model.row("display/bright")
    );
}

#[test]
fn a_tap_on_a_row_activates_it_with_no_hover_first() {
    let mut b = both();
    let r = b.h.rect(row_id("display/hdr"));
    b.h.touch_tap(r.x + 4.0, r.y + 4.0);
    b.frame();
    b.frame();
    let ev = drain_new(&mut b);
    assert_eq!(
        ev,
        vec![SettingsChange::Changed {
            path: "display/hdr".into(),
            value: Value::Bool(false)
        }]
    );
}

#[test]
fn text_and_action_rows_report_the_same_outcomes() {
    let mut b = both();
    for _ in 0..3 {
        b.h.key(KeyName::Down);
        b.frame();
    }
    b.h.key(KeyName::Enter);
    b.frame();
    b.frame();
    assert_eq!(
        drain_new(&mut b),
        vec![SettingsChange::EditText("display/name".into())]
    );
    b.h.key(KeyName::Down);
    b.frame();
    b.h.key(KeyName::Enter);
    b.frame();
    b.frame();
    assert_eq!(
        drain_new(&mut b),
        vec![SettingsChange::Run("display/reset".into())]
    );
}

#[test]
fn category_page_lists_one_row_per_category_and_a_tap_opens_it() {
    let (dw, dh) = dp_size();
    let mut s = SettingsScreen::new(model());
    let mut h = Harness::new(Look::cinema(), dw, dh);
    let list = s.list;
    for _ in 0..2 {
        let sc = &mut s;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            sc.apply(r);
            let rows = sc.row_count();
            let win = q.window(list, rows, PITCH_DP);
            sc.build(t, win);
        };
        h.step(1.0 / 60.0, &mut build);
    }
    assert_eq!(s.row_count(), 2);
    let r = h.rect(glass_bench_widgets::settings::category_id(1));
    h.touch_tap(r.x + 4.0, r.y + 4.0);
    for _ in 0..2 {
        let sc = &mut s;
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
            sc.apply(r);
            let rows = sc.row_count();
            let win = q.window(list, rows, PITCH_DP);
            sc.build(t, win);
        };
        h.step(1.0 / 60.0, &mut build);
    }
    assert_eq!(s.page, Page::Path("audio".into()));
    assert_eq!(s.title(), "Audio");
}

#[test]
fn a_long_page_builds_only_the_visible_rows() {
    let rows: Vec<Row> = (0..5000)
        .map(|i| Row::toggle(&format!("r{i}"), &format!("Row {i}"), i % 2 == 0))
        .collect();
    let mut s = SettingsScreen::new(SettingsModel::new(vec![Category::new("big", "Big", rows)]));
    s.open("big");
    let (dw, dh) = dp_size();
    let mut h = Harness::new(Look::cinema(), dw, dh);
    let list = s.list;
    let mut build = |t: &mut Tree, r: &Responses, q: &Query| {
        s.apply(r);
        let n = s.row_count();
        let win = q.window(list, n, PITCH_DP);
        s.build(t, win);
    };
    h.settle(&mut build);
    assert!(h.ui.tree.nodes.len() < 120, "{}", h.ui.tree.nodes.len());
}
