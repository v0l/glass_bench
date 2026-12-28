use glass_bench_core::Rect;
use glass_bench_core::prelude::*;
use glass_bench_paint::Painter;

use crate::components::glass;
use crate::input::TextMeasure;
use crate::theme::Skin;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hint<'a> {
    pub key: &'a str,
    pub label: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HintCell {
    pub key: Rect,
    pub label_x: f32,
    pub label_w: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HintBarLayout {
    pub bar: Rect,
    pub shown: usize,
    pub cells: Vec<HintCell>,
}

pub fn hint_bar_layout(
    m: &mut dyn TextMeasure,
    s: &Skin,
    hints: &[Hint],
    area: Rect,
    top: f32,
) -> HintBarLayout {
    let m = &mut s.theme.type_scale.measure(m);
    let k = &s.theme.key_hints;
    let bold = s.theme.type_scale.bold;
    let medium = s.theme.type_scale.medium;
    let sizes: Vec<(f32, f32)> = hints
        .iter()
        .map(|h| {
            (
                m.width(h.key, k.cap_size, bold) + k.cap_pad,
                m.width(h.label, k.label_size, medium),
            )
        })
        .collect();
    let room = area.w - k.room_margin * 2.0 - k.room_margin;
    let total = |n: usize| {
        sizes[..n]
            .iter()
            .map(|(kw, l)| kw + k.cap_gap + l + k.cell_gap)
            .sum::<f32>()
    };
    let mut shown = hints.len();
    while shown > 1 && total(shown) > room {
        shown -= 1;
    }
    let w = total(shown) + k.cap_gap;
    let bar = Rect::new(area.x + (area.w - w) * 0.5, top, w, k.bar_h);
    let mut x = bar.x + k.bar_pad;
    let cells = sizes[..shown]
        .iter()
        .map(|(kw, lw)| {
            let key = Rect::new(x, bar.y + k.cap_dy, *kw, k.cap_h);
            let cell = HintCell {
                key,
                label_x: key.right() + k.cap_gap,
                label_w: *lw + k.label_slack,
            };
            x += kw + k.cap_gap + lw + k.cell_gap;
            cell
        })
        .collect();
    HintBarLayout { bar, shown, cells }
}

pub fn hint_bar(p: &mut Painter, s: &Skin, hints: &[Hint], layout: &HintBarLayout, alpha: f32) {
    let t = &s.theme.type_scale;
    let k = &s.theme.key_hints;
    p.push_alpha(alpha);
    glass(p, s, layout.bar, layout.bar.h * 0.5, k.bar_dark);
    for (hint, cell) in hints.iter().zip(&layout.cells) {
        p.fill(cell.key, k.cap_radius, s.paper(k.cap_alpha));
        p.text(
            cell.key.x + k.cap_pad * 0.5,
            cell.key.y + k.cap_text_dy,
            hint.key,
            t.style(k.cap_size, t.bold, s.theme.ink).width(cell.key.w),
        );
        p.text(
            cell.label_x,
            layout.bar.y + k.label_dy,
            hint.label,
            t.style(k.label_size, t.medium, s.txt(k.label_alpha))
                .width(cell.label_w),
        );
    }
    p.pop_alpha();
}
