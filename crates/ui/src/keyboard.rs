use glass_bench_core::Rect;
use glass_bench_core::keyboard::{Cell, Keyboard};
use glass_bench_core::prelude::*;
use glass_bench_core::router::Hits;
use glass_bench_paint::{Painter, TextAlign};

use crate::components::{pill_focus, selected_fill};
use crate::input::TextMeasure;
use crate::theme::{KeyboardTokens, Skin, read_default_theme};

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
    read_default_theme(|th| keyboard_layout_themed(kb, &th.keyboard, area, max_key_h, min_key_h))
}

pub fn keyboard_layout_themed(
    kb: &Keyboard,
    t: &KeyboardTokens,
    area: Rect,
    max_key_h: f32,
    min_key_h: f32,
) -> KeyboardLayout {
    let l = kb.layout();
    let rows = l.row_count() + 1;
    let gap = l.key_gap;
    let unit_w = area.w / l.width().max(t.width_epsilon);
    let gap_px = gap * unit_w;
    let fit_h = (area.h - gap_px * (rows as f32 - 1.0)) / rows as f32;
    let key_h = fit_h.clamp(min_key_h.min(fit_h.max(1.0)), max_key_h);
    let unit = unit_w.min((key_h * t.unit_ratio) / l.key_w).max(1.0);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTone {
    Plain,
    Primary,
    Lit,
}

impl KeyTone {
    pub fn of(cell: Cell, shift: bool) -> KeyTone {
        match cell {
            Cell::Done => KeyTone::Primary,
            Cell::Shift if shift => KeyTone::Lit,
            _ => KeyTone::Plain,
        }
    }
}

pub fn key(
    p: &mut Painter,
    s: &Skin,
    m: &mut dyn TextMeasure,
    rect: Rect,
    label: &str,
    focus: f32,
    tone: KeyTone,
) {
    let size = key_label_size(m, s, rect, label);
    paint_key(p, s, rect, label, focus, tone, size);
}

pub fn key_label_size(m: &mut dyn TextMeasure, s: &Skin, rect: Rect, label: &str) -> f32 {
    let m = &mut s.theme.type_scale.measure(m);
    let base = (rect.h * s.theme.keyboard.label_ratio).round();
    let inner = rect.w - s.theme.spacing.control_inset * 2.0;
    let natural = m.width(label, base, s.theme.type_scale.medium);
    if natural <= inner || natural <= 0.0 {
        base
    } else {
        base * inner.max(0.0) / natural
    }
}

pub fn key_fitted(
    p: &mut Painter,
    s: &Skin,
    m: &mut dyn TextMeasure,
    rect: Rect,
    label: &str,
    focus: f32,
    tone: KeyTone,
) {
    let size = key_label_size(m, s, rect, label);
    paint_key(p, s, rect, label, focus, tone, size);
}

fn paint_key(
    p: &mut Painter,
    s: &Skin,
    rect: Rect,
    label: &str,
    focus: f32,
    tone: KeyTone,
    size: f32,
) {
    let th = &s.theme;
    let k = &th.keyboard;
    let radius = rect.h * k.radius_ratio;
    let rest = match tone {
        KeyTone::Plain => k.rest_alpha,
        KeyTone::Primary => k.tone_alpha,
        KeyTone::Lit => {
            selected_fill(p, s, rect, radius, th.selected_look(k.tone_alpha), 1.0);
            0.0
        }
    };
    pill_focus(
        p,
        s,
        rect,
        radius,
        focus,
        rest,
        th.focus.button_glow_blur * k.glow_ratio,
    );
    let ink = s
        .paper(k.ink_alpha)
        .mix(th.ink, if s.pointer { 0.0 } else { focus });
    p.text(
        rect.x,
        rect.y + (rect.h - size * th.type_scale.line_height) * 0.5,
        label,
        th.type_scale
            .style(size, th.type_scale.medium, ink)
            .width(rect.w)
            .lines(1)
            .align(TextAlign::Center),
    );
}

pub fn keyboard(
    p: &mut Painter,
    s: &Skin,
    m: &mut dyn TextMeasure,
    kb: &Keyboard,
    layout: &KeyboardLayout,
    focus: Option<(usize, f32)>,
) {
    paint_board(p, s, m, kb, layout, focus);
}

pub fn keyboard_fitted(
    p: &mut Painter,
    s: &Skin,
    m: &mut dyn TextMeasure,
    kb: &Keyboard,
    layout: &KeyboardLayout,
    focus: Option<(usize, f32)>,
) {
    keyboard(p, s, m, kb, layout, focus);
}

fn paint_board(
    p: &mut Painter,
    s: &Skin,
    m: &mut dyn TextMeasure,
    kb: &Keyboard,
    layout: &KeyboardLayout,
    focus: Option<(usize, f32)>,
) {
    for k in &layout.keys {
        let Some(cell) = kb.cell(k.row, k.col) else {
            continue;
        };
        let f = match focus {
            Some((i, f)) if i == k.row * 1000 + k.col => f,
            _ => 0.0,
        };
        let label = kb.label(cell);
        let tone = KeyTone::of(cell, kb.shift);
        key(p, s, m, k.rect, &label, f, tone);
    }
}

pub fn focus_key(kb: &Keyboard, amount: f32) -> Option<(usize, f32)> {
    let (r, c) = kb.focus();
    Some((r * 1000 + c, amount))
}
