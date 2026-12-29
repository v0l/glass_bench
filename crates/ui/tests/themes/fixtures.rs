#![allow(dead_code)]

use glass_bench_core::Color;
use glass_bench_ui::{FrameStyleOverride, Framed, Insets, PILL, Theme};

fn radius(v: f32) -> FrameStyleOverride {
    FrameStyleOverride {
        radius: Some(v),
        ..FrameStyleOverride::NONE
    }
}

pub fn flat(base: Theme) -> Theme {
    base.with_frame_override_all(FrameStyleOverride {
        radius: Some(0.0),
        pad: Some(Insets::all(6.0)),
        gap: Some(2.0),
        border: Some(1.0),
        min_height: Some(44.0),
    })
}

pub fn rounded(base: Theme) -> Theme {
    base.with_frame_override_all(FrameStyleOverride {
        radius: Some(28.0),
        pad: Some(Insets::all(40.0)),
        gap: Some(24.0),
        border: Some(3.0),
        min_height: Some(72.0),
    })
    .with_frame_override(Framed::Card, radius(36.0))
    .with_frame_override(Framed::Toast, radius(PILL))
}

pub fn scaled() -> Theme {
    let mut t = Theme::cinema();
    t.paper = Color::hex(0xdcebf5);
    t.ink = Color::hex(0x1b1230);
    t.accent = Color::hex(0x2bb673);
    let mut t = t
        .with_frame_override(Framed::Panel, radius(88.0))
        .with_frame_override(Framed::Card, radius(40.0))
        .with_frame_override(Framed::Skeleton, radius(40.0));
    t.name = "scaled";
    t.type_scale.tab = 37.5;
    t.type_scale.button = 40.0;
    t.type_scale.title = 42.5;
    t.type_scale.hint = 35.0;
    t.type_scale.caption = 25.0;
    t.type_scale.display = 65.0;
    t.spacing.tab_height = 100.0;
    t.spacing.tab_pad = 40.0;
    t.spacing.tab_gap = 15.0;
    t.spacing.button_height = 110.0;
    t.spacing.button_pad = 60.0;
    t.spacing.pill_gap = 15.0;
    t
}
