use glass_bench_core::Color;
use glass_bench_ui::{FrameStyleOverride, Framed, Insets, Skin, Theme, image_card_title_size};

fn styled() -> Theme {
    let mut t = Theme::cinema();
    t.accent = Color::hex(0x3a7bd5);
    t.on_accent = Color::hex(0x101018);
    let mut t = t.with_frame_override(
        Framed::ImageCard,
        FrameStyleOverride {
            pad: Some(Insets::all(10.0)),
            gap: Some(4.0),
            ..FrameStyleOverride::NONE
        },
    );
    t.image_card.radius = Some(6.0);
    t.image_card.title_min = Some(18.0);
    t.image_card.title_max = Some(40.0);
    t.image_card.title_width_ratio = 0.09;
    t.image_card.title_lines = 3;
    t.image_card.meta_size = Some(15.0);
    t.image_card.meta_alpha = 0.7;
    t.image_card.scrim_alpha = 0.6;
    t.image_card.scrim_extra = 24.0;
    t.image_card.placeholder_mix = 0.3;
    t
}

#[test]
fn image_card_tokens_and_the_accent_roles_set_from_code() {
    let t = styled();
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
    let skin = Skin::new(t);
    assert_eq!(image_card_title_size(&skin, 5000.0), 40.0);
    assert_eq!(image_card_title_size(&skin, 10.0), 18.0);
}

#[test]
fn the_default_image_card_leaves_optional_tokens_unset() {
    let c = Theme::cinema().image_card;
    assert_eq!((c.radius, c.title_min, c.title_max), (None, None, None));
}
