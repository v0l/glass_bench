use glass_bench_core::prelude::*;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Halo, Painter, TextAlign, TextMeasurer, TextureId};

use crate::components::pill;
use crate::theme::Skin;

#[derive(Clone, Copy, Debug)]
pub struct CardImage {
    pub tex: TextureId,
    pub size: (u32, u32),
    pub fade: f32,
    pub accent: Color,
}

#[derive(Clone, Copy, Debug)]
pub struct CardArt<'a> {
    pub title: &'a str,
    pub from: Color,
    pub to: Color,
    pub image: Option<CardImage>,
    pub progress: Option<f32>,
    pub tag: Option<&'a str>,
    pub tag_fill: Option<Color>,
    pub note: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub struct CardLook {
    pub focus: f32,
    pub shine: Option<f32>,
    pub dim: f32,
    pub drift: (f32, f32),
    pub title_below: bool,
    pub title_inside: bool,
    pub radius: f32,
    pub badges: bool,
}

impl CardLook {
    pub fn new(s: &Skin, focus: f32) -> CardLook {
        CardLook {
            focus,
            shine: None,
            dim: s.theme.card.dim,
            drift: (0.0, 0.0),
            title_below: true,
            title_inside: false,
            radius: s.theme.radii.card,
            badges: true,
        }
    }
}

fn focus_overshoot(focus: f32) -> f32 {
    focus.clamp(0.0, 1.25)
}

impl Skin {
    pub fn card_growth(&self, focus: f32) -> (f32, f32) {
        let c = &self.theme.card;
        let margin = if self.pointer {
            c.pointer_ring_grow
        } else {
            0.0
        };
        (margin, 1.0 + c.focus_scale_gain * focus_overshoot(focus))
    }
}

#[allow(clippy::too_many_arguments)]
pub fn card(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    s: &Skin,
    rect: Rect,
    art: &CardArt,
    look: &CardLook,
    clock: f32,
    extra: &mut dyn FnMut(&mut dyn TextMeasurer, &mut Painter),
) {
    let c = &s.theme.card;
    let ts = &s.theme.type_scale;
    let f = focus_overshoot(look.focus);
    let fc = f.min(1.0);
    let radius = look.radius;
    let (margin, scale) = s.card_growth(look.focus);
    p.push_scale_inward(rect, margin, scale);
    let accent = art
        .image
        .map(|i| i.accent)
        .unwrap_or(art.to.mix(c.accent_ring_tint, c.art_tint_mix));
    if fc > 0.02 {
        p.shadow(
            rect,
            radius,
            c.focus_shadow_blur + c.focus_shadow_gain * fc,
            c.shadow_color.alpha(c.focus_shadow_alpha * fc),
            0.0,
            c.focus_shadow_dy + c.focus_shadow_dy_gain * fc,
        );
        if s.pointer {
            p.ring(
                rect.inflate(c.pointer_ring_grow),
                radius + c.pointer_ring_grow,
                c.pointer_ring_width,
                s.paper(c.pointer_ring_alpha * fc),
            );
        } else {
            p.glow(
                rect.inflate(c.glow_inflate * fc),
                radius + c.glow_inflate,
                c.glow_blur + c.glow_blur_gain * fc,
                accent.alpha(c.glow_alpha * fc),
            );
            let halo = Halo {
                grow: c.halo_inflate * fc,
                blur: c.halo_blur,
                color: s.paper(c.halo_alpha * fc),
                ring_width: c.halo_ring_width,
            };
            p.halo(rect, radius, &halo);
        }
    } else {
        p.shadow(
            rect,
            radius,
            c.rest_shadow_blur,
            c.shadow_color.alpha(c.rest_shadow_alpha),
            0.0,
            c.rest_shadow_dy,
        );
    }
    p.gradient(rect, radius, art.from, art.to, c.art_angle);
    crate::components::wash(
        p,
        rect,
        radius,
        c.wash_from,
        c.wash_to,
        c.wash_angle,
        c.wash_alpha,
    );
    let initial: String = art
        .title
        .chars()
        .next()
        .map(|ch| ch.to_string())
        .unwrap_or_default();
    let letter_a = c.initial_alpha * (1.0 - art.image.map(|i| i.fade).unwrap_or(0.0));
    if letter_a > 0.004 && !look.title_inside {
        let shown = art.from.mix(art.to, 0.5);
        p.text(
            rect.x,
            rect.y + rect.h * c.initial_top,
            &initial,
            ts.style(
                rect.h * c.initial_size,
                ts.bold,
                s.on_accent(shown).alpha(letter_a),
            )
            .width(rect.w)
            .align(TextAlign::Center),
        );
    }
    match art.image {
        Some(i) => {
            let par = c.parallax_gain * fc;
            let fx = (0.5 + par * (look.drift.0 / c.parallax_div)).clamp(0.0, 1.0);
            let fy = (c.image_focus_y + par * (look.drift.1 / c.parallax_div)).clamp(0.0, 1.0);
            p.image_cover(
                i.tex,
                i.size,
                rect,
                radius,
                (fx, fy),
                Color::WHITE.alpha(i.fade),
            );
        }
        None => {
            let sweep = (clock * c.placeholder_shine_rate).rem_euclid(c.placeholder_shine_period)
                / c.placeholder_shine_period;
            p.push_clip(rect);
            p.shine(rect, radius, sweep, s.paper(c.placeholder_shine_alpha));
            p.pop_clip();
        }
    }
    if look.dim > 0.0 {
        let dim = if s.theme.high_contrast {
            look.dim * c.high_contrast_dim_factor
        } else {
            look.dim
        };
        p.fill(rect, radius, s.ink(dim * (1.0 - fc)));
    }
    if let Some(pr) = art.progress {
        let bar = Rect::new(
            rect.x + c.progress_inset,
            rect.bottom() - c.progress_bottom,
            rect.w - c.progress_inset * 2.0,
            c.progress_height,
        );
        p.gradient(
            Rect::new(
                rect.x,
                rect.bottom() - c.progress_fade_height,
                rect.w,
                c.progress_fade_height,
            ),
            radius,
            s.ink(0.0),
            s.ink(c.progress_fade_alpha),
            c.fade_angle,
        );
        p.fill(
            bar,
            c.progress_height * 0.5,
            s.paper(c.progress_track_alpha),
        );
        p.fill(
            Rect::new(bar.x, bar.y, bar.w * pr, bar.h),
            c.progress_height * 0.5,
            s.paper(c.progress_fill_alpha),
        );
    }
    if let Some(tag) = art.tag {
        let style = ts.style(c.chip_size, ts.bold, s.txt(0.95));
        let tw = r.measure_text(tag, &style).width;
        let chip = Rect::new(
            rect.x + c.chip_inset,
            rect.y + c.chip_inset,
            tw + c.chip_pad * 2.0,
            c.chip_height,
        );
        p.fill(
            chip,
            c.chip_height * 0.5,
            art.tag_fill.unwrap_or(s.ink(c.chip_fill_alpha)),
        );
        p.ring(
            chip,
            c.chip_height * 0.5,
            c.chip_ring_width,
            s.paper(c.chip_ring_alpha),
        );
        p.text(
            chip.x + c.chip_pad,
            chip.y + c.chip_text_dy,
            tag,
            style.width(tw + c.chip_text_slack),
        );
    }
    if look.badges {
        extra(r, p);
    }
    if fc > 0.02 && s.theme.high_contrast {
        p.ring(
            rect.inflate(c.high_contrast_ring_grow),
            radius + c.high_contrast_ring_grow,
            c.high_contrast_ring_width,
            c.high_contrast_ring_color.alpha(fc),
        );
    }
    if fc > 0.02 {
        p.ring(
            rect.inflate(1.0),
            radius,
            c.edge_ring_width,
            s.paper(c.edge_ring_alpha * fc),
        );
        p.ring(
            rect.inflate(-2.0),
            radius - 2.0,
            c.edge_ring_width,
            accent
                .mix(c.accent_ring_tint, c.accent_ring_mix)
                .alpha(c.accent_ring_alpha * fc),
        );
    }
    if let Some(sh) = look.shine {
        p.shine(rect, radius, sh, s.paper(c.shine_alpha));
    }
    if look.title_inside {
        p.gradient(
            Rect::new(
                rect.x,
                rect.bottom() - c.progress_fade_height,
                rect.w,
                c.progress_fade_height,
            ),
            radius,
            s.ink(0.0),
            s.ink(c.progress_fade_alpha),
            c.fade_angle,
        );
        let size = c.title_size + c.hero_title_grow;
        p.text(
            rect.x + c.chip_inset + c.hero_inset_extra,
            rect.bottom() - c.chip_inset - size * ts.line_height,
            art.title,
            ts.style(size, ts.bold, s.txt(0.98))
                .width(rect.w - (c.chip_inset + c.hero_inset_extra) * 2.0)
                .lines(1),
        );
    }
    if let Some(note) = art.note
        && fc > 0.6
    {
        p.text(
            rect.x + 2.0,
            rect.bottom() + c.title_gap + c.title_focus_lift * fc,
            note,
            ts.style(
                c.chip_size + 2.0,
                ts.medium,
                s.txt(c.title_rest_alpha + (1.0 - c.title_rest_alpha) * fc),
            )
            .width(rect.w * 1.4)
            .lines(3),
        );
    }
    if look.title_below {
        let a = c.title_rest_alpha + (1.0 - c.title_rest_alpha) * fc;
        let style = s
            .theme
            .type_scale
            .style(
                c.title_size,
                if fc > 0.5 { ts.bold } else { ts.medium },
                s.txt(a),
            )
            .width(rect.w)
            .lines(1);
        p.text(
            rect.x + 2.0,
            rect.bottom() + c.title_gap + c.title_focus_lift * fc,
            art.title,
            style,
        );
    }
    p.pop_transform();
}

pub fn corner_pills(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    s: &Skin,
    rect: Rect,
    items: &[(&str, bool)],
    has_progress: bool,
) {
    let c = &s.theme.card;
    let h = (rect.h * c.pill_h_ratio).clamp(c.pill_h_min, c.pill_h_max);
    let size = (h * 0.55).round();
    let room = rect.w - c.pill_inset * 2.0;
    let mut widths = Vec::new();
    let mut used = 0.0;
    for (text, _) in items {
        let w = crate::components::pill_width(r, s, text, size);
        let need = used + w + if widths.is_empty() { 0.0 } else { c.pill_gap };
        if need > room {
            break;
        }
        used = need;
        widths.push(w);
    }
    let lift = if has_progress {
        c.pill_lift_progress
    } else {
        c.pill_lift
    };
    let top = rect.bottom() - lift - h;
    let mut x = rect.x + c.pill_inset;
    for (i, w) in widths.iter().enumerate() {
        let (text, solid) = items[i];
        pill(r, p, s, x, top, h, text, solid);
        x += w + c.pill_gap;
    }
}

pub struct HeroArgs<'a> {
    pub title: &'a str,
    pub meta: String,
    pub overview: Option<&'a str>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub alpha: f32,
    pub title_size: f32,
    pub overview_lines: usize,
    pub bottom: f32,
}

pub fn hero_text(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    s: &Skin,
    a: &HeroArgs,
    extra: &mut dyn FnMut(&mut dyn TextMeasurer, &mut Painter, f32) -> f32,
) -> f32 {
    let h = &s.theme.hero;
    let ts = &s.theme.type_scale;
    let mut y = a.y;
    p.push_alpha(a.alpha);
    let mut title = ts
        .style(a.title_size, ts.bold, s.theme.paper)
        .width(a.width)
        .lines(2)
        .leading(h.title_leading);
    if r.measure_text(a.title, &title).lines > 1 {
        title.size = (a.title_size * h.title_shrink).round();
    }
    let m = r.measure_text(a.title, &title);
    p.text(a.x, y, a.title, title);
    y += m.height + h.title_gap;
    p.text(
        a.x,
        y,
        &a.meta,
        ts.style(h.meta_size, ts.medium, s.txt(h.meta_alpha))
            .width(a.width)
            .lines(1),
    );
    y += h.meta_size * ts.line_height + h.meta_gap;
    y += extra(r, p, y);
    if let Some(o) = a.overview {
        let line_h = h.body_size * h.body_leading;
        let fit = ((a.bottom - y) / line_h).floor().max(0.0) as usize;
        let lines = a.overview_lines.min(fit);
        if lines > 0 {
            let style = ts
                .style(h.body_size, ts.regular, s.txt(h.body_alpha))
                .width(a.width.min(h.body_max_width))
                .lines(lines)
                .leading(h.body_leading);
            let m = r.measure_text(o, &style);
            p.text(a.x, y, o, style);
            y += m.height;
        }
    }
    p.pop_alpha();
    y
}
