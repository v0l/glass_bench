#![cfg(feature = "toml")]

use glass_bench_ui::theme::Theme;

const GENERIC: &str = r##"
[colors]
paper = "#dcebf5"
ink = [0.05, 0.05, 0.06]
accent = "#2bb673"

[tokens]
name = "fixture"

[tokens.radii]
card = 10.0

[tokens.type_scale]
title = 20.0
bold = 700

[tokens.spacing]
button_height = 48.0

[tokens.text_input]
caret = "ink"
min_height = 46.0

[tokens.plan]
alarm_color = "#ff0000"

[tokens.chart]
target_ticks = 7

[tokens.icons]
stroke = 4.0

[segmented.frame]
pad = [10.0]
"##;

const STRUCTS: [(&str, &str); 35] = [
    ("menu", "MenuTokens"),
    ("header_bar", "HeaderBarTokens"),
    ("avatar", "AvatarTokens"),
    ("glass", "GlassTokens"),
    ("focus", "FocusTokens"),
    ("card", "CardTokens"),
    ("hero", "HeroTokens"),
    ("list", "ListTokens"),
    ("segmented", "SegmentedTokens"),
    ("slider", "SliderTokens"),
    ("text_input", "TextInputTokens"),
    ("chart", "ChartTokens"),
    ("plan", "PlanTokens"),
    ("image_card", "ImageCardTokens"),
    ("panel", "PanelTokens"),
    ("settings", "SettingsTokens"),
    ("toast", "ToastTokens"),
    ("button", "ButtonTokens"),
    ("tab", "TabTokens"),
    ("chip", "ChipTokens"),
    ("key_hints", "KeyHintTokens"),
    ("back_pill", "BackPillTokens"),
    ("scroll_view", "ScrollViewTokens"),
    ("transport", "TransportTokens"),
    ("feed_stack", "FeedStackTokens"),
    ("room_tile", "RoomTileTokens"),
    ("epg", "EpgTokens"),
    ("keyboard", "KeyboardTokens"),
    ("badge", "BadgeTokens"),
    ("icons", "IconTokens"),
    ("text", "TextTokens"),
    ("radii", "Radii"),
    ("type_scale", "TypeScale"),
    ("spacing", "Spacing"),
    ("motion", "MotionPreset"),
];

const OTHER_FIELDS: [&str; 11] = [
    "parts",
    "name",
    "paper",
    "ink",
    "accent",
    "on_accent",
    "palette",
    "frame",
    "frames",
    "high_contrast",
    "reduced_motion",
];

fn rust_fields(src: &str, name: &str) -> Vec<String> {
    let head = format!("pub struct {name} {{");
    let start = src.find(&head).unwrap() + head.len();
    let end = src[start..].find("\n}").unwrap() + start;
    src[start..end]
        .lines()
        .filter_map(|l| l.trim().strip_prefix("pub "))
        .map(|l| l.split(':').next().unwrap().to_string())
        .collect()
}

#[test]
fn a_toml_theme_sets_tokens_in_every_section() {
    let t = Theme::from_toml(Theme::cinema(), GENERIC).unwrap();
    assert_eq!(t.name, "fixture");
    assert_eq!(t.radii.card, 10.0);
    assert_eq!(t.radii.panel, Theme::cinema().radii.panel);
    assert_eq!(t.type_scale.bold, 700);
    assert_eq!(t.spacing.button_height, 48.0);
    assert_eq!(t.chart.target_ticks, 7);
    assert_eq!(t.icons.stroke, 4.0);
    assert!((t.accent.b - 0.451).abs() < 0.01);
    assert_eq!(t.segmented.pad, 10.0);
}

#[test]
fn unknown_token_keys_name_the_key() {
    let e = Theme::from_toml(Theme::cinema(), "[tokens.radii]\nbogus = 1.0\n").unwrap_err();
    assert!(e.contains("tokens.radii.bogus"), "{e}");
    let e = Theme::from_toml(Theme::cinema(), "[tokens.nothing]\nx = 1.0\n").unwrap_err();
    assert!(e.contains("nothing"), "{e}");
    let e = Theme::from_toml(Theme::cinema(), "[tokens]\nwat = 1.0\n").unwrap_err();
    assert!(e.contains("wat"), "{e}");
}

#[test]
fn every_theme_field_has_a_key() {
    let src = include_str!("../src/theme.rs");
    let theme = Theme::cinema();
    let known: Vec<&str> = STRUCTS.iter().map(|(k, _)| *k).collect();
    let mut listed: Vec<&str> = Theme::SECTIONS.to_vec();
    listed.sort();
    let mut expect = known.clone();
    expect.sort();
    assert_eq!(listed, expect);
    for f in rust_fields(src, "Theme") {
        assert!(
            known.contains(&f.as_str()) || OTHER_FIELDS.contains(&f.as_str()),
            "Theme.{f} has no toml key"
        );
    }
    for (name, struct_name) in STRUCTS {
        let keys: Vec<String> = theme
            .section(name)
            .unwrap()
            .keys()
            .iter()
            .map(|k| k.to_string())
            .collect();
        assert_eq!(keys, rust_fields(src, struct_name), "{name}");
    }
}

#[test]
fn a_theme_survives_a_round_trip_through_toml() {
    for theme in [Theme::cinema(), Theme::daylight()] {
        let back = Theme::from_toml(Theme::cinema(), &theme.to_toml()).unwrap();
        assert_eq!(back, theme.resolve(), "{}", theme.name);
    }
    let t = Theme::from_toml(Theme::cinema(), GENERIC).unwrap();
    let back = Theme::from_toml(Theme::daylight(), &t.to_toml()).unwrap();
    assert_eq!(back, t);
}
