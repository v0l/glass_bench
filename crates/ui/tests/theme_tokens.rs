use glass_bench_ui::theme::Theme;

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
fn every_theme_field_has_a_section() {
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
            "Theme.{f} has no section"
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
