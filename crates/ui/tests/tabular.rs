use std::path::Path;

use glass_bench_core::Rect;
use glass_bench_core::text_field::TextField;
use glass_bench_paint::{Item, Painter, TextMeasurer, TextMetrics, TextStyle};
use glass_bench_ui::{
    Skin, TextInputState, TextMeasure, Theme, text_input_caret_rect, text_input_layout,
    text_input_with,
};

struct Digits;

impl TextMeasurer for Digits {
    fn measure_text(&mut self, text: &str, style: &TextStyle) -> TextMetrics {
        let width = text
            .chars()
            .map(|c| {
                if c == '1' && !style.tabular {
                    4.0
                } else {
                    10.0
                }
            })
            .sum();
        TextMetrics {
            width,
            height: style.size,
            lines: 1,
            truncated: false,
        }
    }
}

fn theme(tabular: bool) -> Theme {
    let mut theme = Theme::cinema();
    theme.type_scale.tabular = tabular;
    theme
}

fn caret_after(tabular: bool, typed: &str) -> f32 {
    let theme = theme(tabular);
    let layout = text_input_layout(&theme, Rect::new(10.0, 10.0, 400.0, 48.0));
    let mut field = TextField::new(64);
    field.set_text(typed);
    let state = TextInputState::new(&theme);
    text_input_caret_rect(&mut Digits, &theme, &layout, &field, &state).x - layout.text.x
}

#[test]
fn a_painted_field_caret_follows_the_tabular_token() {
    assert_eq!(caret_after(false, "1111"), 16.0);
    assert_eq!(caret_after(true, "1111"), 40.0);
    assert_eq!(caret_after(true, "0000"), 40.0);
}

#[test]
fn painted_field_text_carries_the_tabular_token() {
    for tabular in [false, true] {
        let skin = Skin::new(theme(tabular));
        let layout = text_input_layout(&skin.theme, Rect::new(10.0, 10.0, 400.0, 48.0));
        let mut field = TextField::new(64);
        field.set_text("11");
        let mut p = Painter::new(500.0, 100.0);
        let state = TextInputState::new(&skin.theme);
        text_input_with(
            &mut p,
            &skin,
            &mut Digits,
            &layout,
            &field,
            &state,
            1.0,
            "",
            Default::default(),
        );
        let styles: Vec<bool> = p
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Text(t) => Some(t.style.tabular),
                _ => None,
            })
            .collect();
        assert_eq!(styles, [tabular]);
    }
}

#[test]
fn a_measurer_that_only_has_width_still_works_under_the_token() {
    struct Plain;
    impl TextMeasure for Plain {
        fn width(&mut self, text: &str, _: f32, _: u16) -> f32 {
            text.len() as f32
        }
    }
    let theme = theme(true);
    assert_eq!(
        theme.type_scale.measure(&mut Plain).width("11", 12.0, 400),
        2.0
    );
}

#[test]
fn painted_components_take_their_text_style_from_the_type_scale() {
    let own_definition = ["input.rs", "parts.rs", "theme.rs"];
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut bare = Vec::new();
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        if !path.is_file() {
            continue;
        }
        let uses = std::fs::read_to_string(&path)
            .unwrap()
            .matches("TextStyle::new")
            .count();
        let allowed = usize::from(own_definition.contains(&name.as_str()));
        if uses > allowed {
            bare.push((name, uses));
        }
    }
    assert!(bare.is_empty(), "{bare:?}");
}
