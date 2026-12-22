use glass_bench_core::flow::{Dim, FlexStyle, Item, Justify, flex};
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextMeasurer, TextStyle};

use crate::card::CardImage;
use crate::theme::Skin;

#[derive(Clone, Copy, Debug)]
pub struct ImageCardSpec<'a> {
    pub title: &'a str,
    pub meta: &'a str,
    pub image: Option<CardImage>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageCardLayout {
    pub card: Rect,
    pub scrim: Rect,
    pub title: Rect,
    pub meta: Rect,
    pub title_size: f32,
    pub radius: f32,
}

pub fn image_card_title_size(s: &Skin, width: f32) -> f32 {
    let t = &s.theme.image_card;
    let (lo, hi) = s.theme.image_card_title_range();
    (width * t.title_width_ratio).clamp(lo, hi)
}

pub fn image_card_layout(
    r: &mut dyn TextMeasurer,
    s: &Skin,
    card: Rect,
    spec: &ImageCardSpec,
) -> ImageCardLayout {
    let th = &s.theme;
    let t = &th.image_card;
    let inner = card.inflate(-t.inset);
    let title_size = image_card_title_size(s, card.w);
    let title_style = TextStyle::new(title_size, th.type_scale.bold, s.txt(1.0))
        .width(inner.w)
        .lines(t.title_lines);
    let title_h = r.measure_text(spec.title, &title_style).height;
    let meta_h = if spec.meta.is_empty() {
        0.0
    } else {
        th.image_card_meta_size() * th.type_scale.line_height
    };
    let row = |h: f32| Item::auto(0.0, h).height(Dim::Px(h)).shrink(0.0);
    let gap = if meta_h > 0.0 { t.gap } else { 0.0 };
    let placed = flex(
        inner,
        &FlexStyle::column().justify(Justify::End).gap(gap),
        &[row(title_h), row(meta_h)],
    );
    let top = (placed[0].y - t.scrim_extra).max(card.y);
    ImageCardLayout {
        card,
        scrim: Rect::new(card.x, top, card.w, card.bottom() - top),
        title: placed[0],
        meta: placed[1],
        title_size,
        radius: th.image_card_radius().min(card.w.min(card.h) * 0.5),
    }
}

pub fn image_card(p: &mut Painter, s: &Skin, layout: &ImageCardLayout, spec: &ImageCardSpec) {
    let th = &s.theme;
    let t = &th.image_card;
    let ts = &th.type_scale;
    let rect = layout.card;
    match spec.image {
        Some(i) => p.image_cover(
            i.tex,
            i.size,
            rect,
            layout.radius,
            (0.5, th.card.image_focus_y),
            Color::WHITE.alpha(i.fade),
        ),
        None => p.fill(
            rect,
            layout.radius,
            th.accent.mix(th.ink, t.placeholder_mix),
        ),
    }
    p.gradient(
        layout.scrim,
        layout.radius,
        s.ink(0.0),
        s.ink(t.scrim_alpha),
        180.0,
    );
    p.text(
        layout.title.x,
        layout.title.y,
        spec.title,
        TextStyle::new(layout.title_size, ts.bold, s.txt(1.0))
            .width(layout.title.w)
            .lines(t.title_lines),
    );
    if !spec.meta.is_empty() {
        p.text(
            layout.meta.x,
            layout.meta.y,
            spec.meta,
            TextStyle::new(th.image_card_meta_size(), ts.medium, s.txt(t.meta_alpha))
                .width(layout.meta.w)
                .lines(1),
        );
    }
}
