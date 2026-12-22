#![cfg(feature = "toml")]

use glass_bench_ui::{Theme, image_card_title_size};

const STYLED: &str = r##"
[colors]
accent = "#3a7bd5"
on_accent = "#101018"

[tokens.image_card]
radius = 6.0
title_min = 18.0
title_max = 40.0
title_width_ratio = 0.09
title_lines = 3
meta_size = 15.0
meta_alpha = 0.7
scrim_alpha = 0.6
scrim_extra = 24.0
placeholder_mix = 0.3

[image_card.frame]
pad = [10.0]
gap = 4.0
"##;

#[test]
fn every_image_card_token_and_the_accent_roles_load_from_a_theme_file() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    let c = t.image_card;
    assert_eq!(c.radius, Some(6.0));
    assert_eq!(c.title_min, Some(18.0));
    assert_eq!(c.title_max, Some(40.0));
    assert_eq!(c.title_width_ratio, 0.09);
    assert_eq!(c.title_lines, 3);
    assert_eq!(c.meta_size, Some(15.0));
    assert_eq!(c.meta_alpha, 0.7);
    assert_eq!(c.scrim_alpha, 0.6);
    assert_eq!(c.scrim_extra, 24.0);
    assert_eq!(c.placeholder_mix, 0.3);
    assert_eq!(c.inset, 10.0);
    assert_eq!(c.gap, 4.0);
    assert!((t.on_accent.r - 0.0627).abs() < 0.01);
    let skin = glass_bench_ui::Skin::new(t);
    assert_eq!(image_card_title_size(&skin, 5000.0), 40.0);
    assert_eq!(image_card_title_size(&skin, 10.0), 18.0);
}

#[test]
fn an_absent_optional_key_stays_unset_and_a_present_one_sets_it() {
    let base = Theme::cinema();
    assert_eq!(base.image_card.title_max, None);
    let t = Theme::from_toml(Theme::cinema(), "[tokens.image_card]\ntitle_max = 33.0\n").unwrap();
    assert_eq!(t.image_card.title_max, Some(33.0));
    assert_eq!(t.image_card.title_min, None);
    assert_eq!(t.image_card.radius, None);
}

#[test]
fn unset_optional_tokens_survive_a_round_trip_as_unset() {
    let t = Theme::from_toml(Theme::cinema(), STYLED).unwrap();
    let back = Theme::from_toml(Theme::cinema(), &t.to_toml()).unwrap();
    assert_eq!(back.image_card, t.image_card);
    let plain = Theme::from_toml(Theme::cinema(), &Theme::cinema().to_toml()).unwrap();
    assert_eq!(plain.image_card.title_max, None);
}
