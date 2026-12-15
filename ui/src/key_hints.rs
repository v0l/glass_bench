use glass_bench_core::Rect;
use glass_bench_core::prelude::*;
use glass_bench_paint::{Painter, TextStyle};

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

const CAP_SIZE: f32 = 24.0;
const LABEL_SIZE: f32 = 26.0;
const CAP_PAD: f32 = 28.0;
const CAP_GAP: f32 = 12.0;
const CELL_GAP: f32 = 36.0;
const CAP_H: f32 = 42.0;
const BAR_H: f32 = 68.0;
const BAR_PAD: f32 = 24.0;
const BAR_ROOM_MARGIN: f32 = 80.0;

pub fn hint_bar_layout(
    m: &mut dyn TextMeasure,
    s: &Skin,
    hints: &[Hint],
    area: Rect,
    top: f32,
) -> HintBarLayout {
    let bold = s.theme.type_scale.bold;
    let medium = s.theme.type_scale.medium;
    let sizes: Vec<(f32, f32)> = hints
        .iter()
        .map(|h| {
            (
                m.width(h.key, CAP_SIZE, bold) + CAP_PAD,
                m.width(h.label, LABEL_SIZE, medium),
            )
        })
        .collect();
    let room = area.w - BAR_ROOM_MARGIN * 2.0 - BAR_ROOM_MARGIN;
    let total = |n: usize| {
        sizes[..n]
            .iter()
            .map(|(k, l)| k + CAP_GAP + l + CELL_GAP)
            .sum::<f32>()
    };
    let mut shown = hints.len();
    while shown > 1 && total(shown) > room {
        shown -= 1;
    }
    let w = total(shown) + CAP_GAP;
    let bar = Rect::new(area.x + (area.w - w) * 0.5, top, w, BAR_H);
    let mut x = bar.x + BAR_PAD;
    let cells = sizes[..shown]
        .iter()
        .map(|(kw, lw)| {
            let key = Rect::new(x, bar.y + 13.0, *kw, CAP_H);
            let cell = HintCell {
                key,
                label_x: key.right() + CAP_GAP,
                label_w: *lw + 4.0,
            };
            x += kw + CAP_GAP + lw + CELL_GAP;
            cell
        })
        .collect();
    HintBarLayout { bar, shown, cells }
}

pub fn hint_bar(p: &mut Painter, s: &Skin, hints: &[Hint], layout: &HintBarLayout, alpha: f32) {
    let t = &s.theme.type_scale;
    p.push_alpha(alpha);
    glass(p, s, layout.bar, layout.bar.h * 0.5, 0.5);
    for (hint, cell) in hints.iter().zip(&layout.cells) {
        p.fill(cell.key, 12.0, s.paper(0.92));
        p.text(
            cell.key.x + CAP_PAD * 0.5,
            cell.key.y + 6.0,
            hint.key,
            TextStyle::new(CAP_SIZE, t.bold, s.theme.ink).width(cell.key.w),
        );
        p.text(
            cell.label_x,
            layout.bar.y + 18.0,
            hint.label,
            TextStyle::new(LABEL_SIZE, t.medium, s.txt(0.9)).width(cell.label_w),
        );
    }
    p.pop_alpha();
}
