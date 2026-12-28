use glass_bench_core::Rect;
use glass_bench_core::settings::{Category, Row, SettingsModel};
use glass_bench_paint::{Item, Painter};
use glass_bench_ui::*;

const LONG: &str =
    "a setting name that is far too long to fit on one line of a narrow phone at all";

#[test]
fn a_long_setting_label_stays_inside_its_row_and_clear_of_the_value() {
    let rows = vec![
        Row::text("t", LONG, LONG),
        Row::choice("c", LONG, &["short"], 0),
        Row::toggle("o", LONG, true),
        Row::link(LONG, LONG, vec![]),
        Row::action("a", LONG),
    ];
    let theme = Theme::cinema();
    for (w, h) in [(390.0, 844.0), (1280.0, 720.0)] {
        let model = SettingsModel::new(vec![Category::new("c", LONG, rows.clone())]);
        let mut v = SettingsView::new(&theme, model);
        let mut p = Painter::new(w, h);
        let area = Rect::new(0.0, 0.0, w, h);
        v.paint(&mut p, &Skin::new(theme), area);
        if w < h {
            v.activate();
            p = Painter::new(w, h);
            v.paint(&mut p, &Skin::new(theme), area);
        }
        let texts: Vec<_> = p
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Text(t) => Some(t),
                _ => None,
            })
            .collect();
        assert!(texts.len() > rows.len(), "{w}: nothing painted");
        for (i, a) in texts.iter().enumerate() {
            let right = |t: &glass_bench_paint::TextItem| t.x + t.style.max_width.unwrap_or(1e9);
            assert_eq!(a.style.max_lines, 1, "{w}: {:?}", a.text);
            assert!(right(a) <= w + 0.5, "{w}: {:?} leaves the screen", a.text);
            for b in &texts[i + 1..] {
                if (a.y - b.y).abs() < 1.0 {
                    assert!(
                        right(a) <= b.x + 0.5 || right(b) <= a.x + 0.5,
                        "{w}: {:?} overlaps {:?}",
                        a.text,
                        b.text
                    );
                }
            }
        }
    }
}
