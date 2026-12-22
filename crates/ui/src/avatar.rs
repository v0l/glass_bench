use glass_bench_core::Rect;
use glass_bench_core::flow::{Edges, FlexStyle, Item, flex};
use glass_bench_paint::Painter;

use crate::card::CardImage;
use crate::theme::{AvatarMetrics, Skin};

#[derive(Clone, Copy, Debug)]
pub struct AvatarSpec {
    pub image: Option<CardImage>,
    pub ringed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AvatarLayout {
    pub outer: Rect,
    pub image: Rect,
    pub ring_width: f32,
}

pub fn avatar_layout(m: &AvatarMetrics, area: Rect, ringed: bool) -> AvatarLayout {
    let side = area.w.min(area.h).max(0.0);
    let outer = Rect::new(
        area.x + (area.w - side) * 0.5,
        area.y + (area.h - side) * 0.5,
        side,
        side,
    );
    let ring_width = if ringed { m.ring_width } else { 0.0 };
    let inset = if ringed {
        (m.ring_width + m.gap).min(side * 0.5)
    } else {
        0.0
    };
    let placed = flex(
        outer,
        &FlexStyle::row(),
        &[Item::auto(0.0, 0.0)
            .grow(1.0)
            .margin(Edges::all(inset))
            .aspect(1.0)],
    );
    AvatarLayout {
        outer,
        image: placed[0],
        ring_width,
    }
}

pub fn avatar(p: &mut Painter, s: &Skin, layout: &AvatarLayout, spec: &AvatarSpec) {
    let th = &s.theme;
    let m = th.avatar_metrics();
    let radius = layout.image.w * 0.5;
    match spec.image {
        Some(i) => p.image_cover(
            i.tex,
            i.size,
            layout.image,
            radius,
            (0.5, th.card.image_focus_y),
            glass_bench_core::Color::WHITE.alpha(i.fade),
        ),
        None => p.fill(
            layout.image,
            radius,
            th.accent.mix(th.ink, th.image_card.placeholder_mix),
        ),
    }
    if spec.ringed && layout.ring_width > 0.0 {
        p.ring(
            layout.outer,
            layout.outer.w * 0.5,
            layout.ring_width,
            m.ring_color,
        );
    }
}
