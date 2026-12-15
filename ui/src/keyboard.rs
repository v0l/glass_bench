use glass_bench_core::Rect;
use glass_bench_core::keyboard::{Cell, Keyboard};
use glass_bench_core::prelude::*;
use glass_bench_core::router::Hits;
use glass_bench_paint::{Painter, TextAlign, TextStyle};

use crate::components::pill_focus;
use crate::theme::Skin;

#[derive(Clone, Debug, PartialEq)]
pub struct KeyRect {
    pub row: usize,
    pub col: usize,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyboardLayout {
    pub bounds: Rect,
    pub keys: Vec<KeyRect>,
    pub unit: f32,
    pub key_h: f32,
}

pub fn keyboard_layout(
    kb: &Keyboard,
    area: Rect,
    max_key_h: f32,
    min_key_h: f32,
) -> KeyboardLayout {
    let l = kb.layout();
    let rows = l.row_count() + 1;
    let gap = l.key_gap;
    let unit_w = area.w / l.width().max(0.001);
    let gap_px = gap * unit_w;
    let fit_h = (area.h - gap_px * (rows as f32 - 1.0)) / rows as f32;
    let key_h = fit_h.clamp(min_key_h.min(fit_h.max(1.0)), max_key_h);
    let unit = unit_w.min((key_h * 1.25) / l.key_w).max(1.0);
    let width = l.width() * unit;
    let x0 = area.x + (area.w - width) * 0.5;
    let pitch = key_h + gap * unit;
    let mut keys = Vec::new();
    for r in 0..l.row_count() {
        for c in 0..l.rows[r].chars().count() {
            let (a, b) = l.key_span(c);
            keys.push(KeyRect {
                row: r,
                col: c,
                rect: Rect::new(
                    x0 + a * unit,
                    area.y + r as f32 * pitch,
                    (b - a) * unit,
                    key_h,
                ),
            });
        }
    }
    for (c, (a, b)) in l.action_spans().iter().enumerate() {
        keys.push(KeyRect {
            row: l.action_row(),
            col: c,
            rect: Rect::new(
                x0 + a * unit,
                area.y + l.action_row() as f32 * pitch,
                (b - a) * unit,
                key_h,
            ),
        });
    }
    let h = pitch * rows as f32 - gap * unit;
    KeyboardLayout {
        bounds: Rect::new(x0, area.y, width, h),
        keys,
        unit,
        key_h,
    }
}

pub fn register_keys(hits: &mut Hits, layout: &KeyboardLayout) {
    for k in &layout.keys {
        hits.item(k.rect, None, k.row, k.col);
    }
}

pub fn keyboard(
    p: &mut Painter,
    s: &Skin,
    kb: &Keyboard,
    layout: &KeyboardLayout,
    focus: Option<(usize, f32)>,
) {
    let th = &s.theme;
    let size = (layout.key_h * 0.42).round();
    for k in &layout.keys {
        let Some(cell) = kb.cell(k.row, k.col) else {
            continue;
        };
        let f = match focus {
            Some((i, f)) if i == k.row * 1000 + k.col => f,
            _ => 0.0,
        };
        let primary = matches!(cell, Cell::Done);
        let on = matches!(cell, Cell::Shift) && kb.shift;
        let rest = if primary || on { 0.24 } else { 0.09 };
        let r = k.rect.h * 0.28;
        pill_focus(p, s, k.rect, r, f, rest, th.focus.button_glow_blur * 0.3);
        let ink = s.paper(0.95).mix(th.ink, if s.pointer { 0.0 } else { f });
        let label = kb.label(cell);
        let size = fit_label(size, k.rect.w, &label);
        p.text(
            k.rect.x,
            k.rect.y + (k.rect.h - size * th.type_scale.line_height) * 0.5,
            &label,
            TextStyle::new(size, th.type_scale.medium, ink)
                .width(k.rect.w)
                .lines(1)
                .align(TextAlign::Center),
        );
    }
}

fn fit_label(size: f32, width: f32, label: &str) -> f32 {
    let n = label.chars().count().max(1) as f32;
    size.min(((width - 4.0) / (n * 0.62)).max(6.0))
}

pub fn focus_key(kb: &Keyboard, amount: f32) -> Option<(usize, f32)> {
    let (r, c) = kb.focus();
    Some((r * 1000 + c, amount))
}
