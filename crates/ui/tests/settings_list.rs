use glass_bench_core::Rect;
use glass_bench_core::Scale;
use glass_bench_core::focus::Key;
use glass_bench_core::settings::{Category, Row, SettingsModel, Value};
use glass_bench_core::text_focus::TextFocus;
use glass_bench_render::Painter;
use glass_bench_ui::*;

fn model() -> SettingsModel {
    SettingsModel::new(vec![
        Category::new(
            "audio",
            "Audio",
            vec![
                Row::toggle("night", "Night mode", false),
                Row::link(
                    "output",
                    "Output",
                    vec![
                        Row::choice("device", "Device", &["Speakers", "HDMI"], 0),
                        Row::number("delay", "Delay", 0.0, -100.0, 100.0, 10.0),
                    ],
                ),
            ],
        ),
        Category::new(
            "network",
            "Network",
            vec![
                Row::text("name", "Device name", "Living room"),
                Row::action("reset", "Reset"),
            ],
        ),
    ])
}

fn view() -> SettingsView {
    SettingsView::new(&Theme::cinema(), model())
}

fn paint(v: &mut SettingsView, w: f32, h: f32) -> Painter {
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let mut p = Painter::new(w, h);
    let area = Rect::new(0.0, 0.0, sc.dp(w), sc.dp(h));
    p.push_scale_about(0.0, 0.0, sc.factor);
    v.paint(&mut p, &Skin::new(Theme::cinema()), area);
    p.pop_transform();
    p
}

#[test]
fn a_wide_screen_shows_categories_beside_the_rows() {
    let mut v = view();
    let p = paint(&mut v, 1920.0, 1080.0);
    let runs = p.text_runs();
    assert!(runs.iter().any(|t| t == "Audio"));
    assert!(runs.iter().any(|t| t == "Network"));
    assert!(runs.iter().any(|t| t == "Night mode"));
}

#[test]
fn a_narrow_screen_stacks_categories_then_pages() {
    let mut v = view();
    let p = paint(&mut v, 390.0, 844.0);
    assert!(p.text_runs().iter().any(|t| t == "Audio"));
    assert!(!p.text_runs().iter().any(|t| t == "Night mode"));
    let mut t = TextFocus::new();
    v.press(Key::Select, &mut t);
    let p = paint(&mut v, 390.0, 844.0);
    assert!(p.text_runs().iter().any(|t| t == "Night mode"));
    assert_eq!(v.depth(), 2);
    assert!(v.press(Key::Back, &mut t));
    assert_eq!(v.depth(), 1);
}

#[test]
fn a_toggle_row_reports_the_change_and_the_app_stores_it() {
    let mut v = view();
    paint(&mut v, 390.0, 844.0);
    let mut t = TextFocus::new();
    v.press(Key::Select, &mut t);
    paint(&mut v, 390.0, 844.0);
    v.press(Key::Select, &mut t);
    assert_eq!(
        v.take_events(),
        vec![SettingsEvent::Changed {
            path: "audio/night".into(),
            value: Value::Bool(true)
        }]
    );
}

#[test]
fn a_deep_link_opens_the_page_with_the_row_focused() {
    let mut v = view();
    assert!(v.open("audio/output/delay"));
    assert_eq!(v.screen(), &Screen::Page("audio/output".into()));
    assert_eq!(v.focus(), 1);
    assert!(!v.open("audio/nothing"));
    let mut t = TextFocus::new();
    paint(&mut v, 390.0, 844.0);
    v.press(Key::Back, &mut t);
    assert_eq!(v.screen(), &Screen::Page("audio".into()));
}

#[test]
fn search_lists_matching_rows_and_a_tap_opens_one() {
    let mut v = view();
    v.search("device");
    paint(&mut v, 1920.0, 1080.0);
    let entries = v.entries();
    assert!(entries.len() >= 2);
    assert!(v.activate());
    assert!(matches!(v.screen(), Screen::Page(_)));
}

#[test]
fn a_tap_on_a_row_activates_it_without_a_hover() {
    let mut v = view();
    paint(&mut v, 1920.0, 1080.0);
    let r = v.hits.rect_of(0, 0).unwrap();
    let (x, y) = r.center();
    assert!(v.tap(x, y));
    assert_eq!(v.take_events().len(), 1);
}

#[test]
fn a_long_page_keeps_the_focused_row_in_view_with_down_presses() {
    let rows: Vec<Row> = (0..60)
        .map(|i| Row::toggle(&format!("r{i}"), &format!("Row {i}"), false))
        .collect();
    let mut v = SettingsView::new(
        &Theme::cinema(),
        SettingsModel::new(vec![Category::new("a", "A", rows)]),
    );
    paint(&mut v, 1280.0, 720.0);
    for _ in 0..40 {
        v.press(Key::Down, &mut TextFocus::new());
        for _ in 0..30 {
            v.step(1.0 / 60.0);
        }
        paint(&mut v, 1280.0, 720.0);
    }
    let r = v
        .hits
        .rect_of(v.focus(), 0)
        .expect("focused row is hit testable");
    assert!(r.h > 0.0);
    assert_eq!(v.focus(), 40);
}
