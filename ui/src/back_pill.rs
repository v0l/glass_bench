use glass_bench_core::Rect;
use glass_bench_core::Scale;
use glass_bench_core::nav::NavStack;
use glass_bench_render::{Painter, TextStyle};

use crate::components::pill_focus;
use crate::input::TextMeasure;
use crate::theme::Skin;

pub const BACK_LABEL: &str = "Back";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackPillLayout {
    pub hit: Rect,
    pub visual: Rect,
    pub text_x: f32,
    pub text_y: f32,
    pub size: f32,
}

pub fn back_pill_layout(
    m: &mut dyn TextMeasure,
    s: &Skin,
    scale: &Scale,
    x: f32,
    y: f32,
) -> BackPillLayout {
    let th = &s.theme;
    let size = th.type_scale.button;
    let min = scale.dp(scale.min_touch());
    let h = min.max(size * th.type_scale.line_height + th.spacing.button_pad * 0.5);
    let tw = m.width(BACK_LABEL, size, th.type_scale.bold);
    let chevron = size;
    let pad = th.spacing.button_pad * 0.6;
    let w = (pad * 2.0 + chevron + tw).max(min);
    let rect = Rect::new(x, y, w, h);
    BackPillLayout {
        hit: rect,
        visual: rect,
        text_x: x + pad + chevron,
        text_y: y + (h - size * th.type_scale.line_height) * 0.5,
        size,
    }
}

pub fn back_pill(p: &mut Painter, s: &Skin, l: &BackPillLayout, focus: f32) {
    let th = &s.theme;
    let f = focus.clamp(0.0, 1.0);
    let r = l.visual.h * 0.5;
    p.fill(l.visual, r, s.ink(0.55));
    pill_focus(p, s, l.visual, r, f, 0.12, th.focus.tab_glow_blur * 0.5);
    p.ring(
        l.visual,
        r,
        th.glass.ring_width,
        s.paper(th.glass.ring_alpha),
    );
    let ink = s.paper(0.95).mix(th.ink, if s.pointer { 0.0 } else { f });
    let mid = l.visual.y + l.visual.h * 0.5;
    let c = l.size * 0.28;
    let x0 = l.visual.x + (l.text_x - l.visual.x) * 0.55;
    let t = l.size * 0.12;
    p.fill(Rect::new(x0 - c, mid - t * 0.5, c * 1.6, t), t * 0.5, ink);
    p.fill(Rect::new(x0 - c, mid - c * 0.9, t, c * 1.2), t * 0.5, ink);
    p.fill(
        Rect::new(x0 - c, mid - c * 0.3 + c * 0.5, t, c * 1.2),
        t * 0.5,
        ink,
    );
    p.text(
        l.text_x,
        l.text_y,
        BACK_LABEL,
        TextStyle::new(l.size, th.type_scale.bold, ink)
            .width(l.visual.w)
            .lines(1),
    );
}

pub fn back_pill_for<S: Clone>(
    nav: &NavStack<S>,
    m: &mut dyn TextMeasure,
    s: &Skin,
    scale: &Scale,
    x: f32,
    y: f32,
) -> Option<BackPillLayout> {
    nav.back_pill_visible()
        .then(|| back_pill_layout(m, s, scale, x, y))
}
