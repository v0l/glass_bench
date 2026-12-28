use glass_bench_core::prelude::F32Math;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextMeasurer, TextStyle};

use crate::icons::{ICON_EXTENT_W, Icon, icon};
use crate::theme::{BadgeMetrics, Skin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub const ALL: [Corner; 4] = [
        Corner::TopLeft,
        Corner::TopRight,
        Corner::BottomLeft,
        Corner::BottomRight,
    ];

    pub fn is_left(self) -> bool {
        matches!(self, Corner::TopLeft | Corner::BottomLeft)
    }

    pub fn is_top(self) -> bool {
        matches!(self, Corner::TopLeft | Corner::TopRight)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeMark {
    None,
    Dot,
    Icon(Icon),
}

#[derive(Clone, Copy, Debug)]
pub struct Badge<'a> {
    pub text: &'a str,
    pub mark: BadgeMark,
    pub ink: Color,
}

fn mark_side(m: &BadgeMetrics, mark: BadgeMark) -> f32 {
    match mark {
        BadgeMark::None => 0.0,
        BadgeMark::Dot => m.dot,
        BadgeMark::Icon(_) => m.mark,
    }
}

fn text_style(s: &Skin, m: &BadgeMetrics, b: &Badge, max_w: f32) -> TextStyle {
    s.theme
        .type_scale
        .style(m.text, s.theme.type_scale.bold, b.ink)
        .width(max_w)
        .lines(1)
}

pub fn badge_size(
    r: &mut dyn TextMeasurer,
    s: &Skin,
    m: &BadgeMetrics,
    b: &Badge,
    max_w: f32,
) -> (f32, f32) {
    let t = r.measure_text(b.text, &text_style(s, m, b, max_w));
    let side = mark_side(m, b.mark);
    let gap = if side > 0.0 && !b.text.is_empty() {
        m.gap
    } else {
        0.0
    };
    let w = m.pad_x * 2.0 + side + gap + F32Math::ceil(t.width);
    let h = F32Math::ceil(side.max(t.height) + m.pad_y * 2.0);
    (w.min(max_w.max(0.0)), h)
}

pub fn badge_at(rect: Rect, m: &BadgeMetrics, corner: Corner, size: (f32, f32)) -> Rect {
    let x = if corner.is_left() {
        rect.x + m.inset
    } else {
        rect.right() - m.inset - size.0
    };
    let y = if corner.is_top() {
        rect.y + m.inset
    } else {
        rect.bottom() - m.inset - size.1
    };
    Rect::new(x, y, size.0, size.1)
}

pub fn badge_pair_layout(
    r: &mut dyn TextMeasurer,
    s: &Skin,
    m: &BadgeMetrics,
    rect: Rect,
    top: bool,
    start: Option<&Badge>,
    end: Option<&Badge>,
) -> (Option<Rect>, Option<Rect>) {
    let (left, right) = if top {
        (Corner::TopLeft, Corner::TopRight)
    } else {
        (Corner::BottomLeft, Corner::BottomRight)
    };
    let room = (rect.w - m.inset * 2.0).max(0.0);
    let end_at = end.map(|b| badge_at(rect, m, right, badge_size(r, s, m, b, room)));
    let taken = end_at.map(|e| e.w + m.gap).unwrap_or(0.0);
    let start_at = start.map(|b| {
        let size = badge_size(r, s, m, b, (room - taken).max(0.0));
        badge_at(rect, m, left, size)
    });
    (start_at, end_at)
}

pub fn badge(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    s: &Skin,
    m: &BadgeMetrics,
    at: Rect,
    b: &Badge,
) {
    let th = &s.theme;
    if m.fill_alpha > 0.0 {
        p.fill(at, m.radius.min(at.h * 0.5), th.ink.alpha(m.fill_alpha));
    }
    let side = mark_side(m, b.mark);
    let mark = Rect::new(at.x + m.pad_x, at.y + (at.h - side) * 0.5, side, side);
    match b.mark {
        BadgeMark::None => {}
        BadgeMark::Dot => {
            if m.halo > 0.0 {
                p.fill(
                    mark.inflate(m.halo),
                    side * 0.5 + m.halo,
                    th.accent.alpha(m.halo_alpha),
                );
            }
            p.fill(mark, side * 0.5, th.accent);
        }
        BadgeMark::Icon(which) => {
            let (cx, cy) = mark.center();
            let half = ICON_EXTENT_W * 0.5;
            p.push_scale_about(cx, cy, side / ICON_EXTENT_W);
            let design = Rect::new(cx - half, cy - half, ICON_EXTENT_W, ICON_EXTENT_W);
            icon(p, design, which, "", th.type_scale.bold, b.ink);
            p.pop_transform();
        }
    }
    if b.text.is_empty() {
        return;
    }
    let gap = if side > 0.0 { m.gap } else { 0.0 };
    let x = mark.right() + gap;
    let room = (at.right() - m.pad_x - x).max(0.0);
    let style = text_style(s, m, b, room);
    let t = r.measure_text(b.text, &style);
    p.text(x, at.y + (at.h - t.height) * 0.5, b.text, style);
}

pub fn corner_badge(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    s: &Skin,
    rect: Rect,
    corner: Corner,
    b: &Badge,
) -> Rect {
    let m = s.theme.badge_metrics();
    let size = badge_size(r, s, &m, b, (rect.w - m.inset * 2.0).max(0.0));
    let at = badge_at(rect, &m, corner, size);
    badge(r, p, s, &m, at, b);
    at
}

pub fn badge_pair(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    s: &Skin,
    rect: Rect,
    top: bool,
    start: Option<&Badge>,
    end: Option<&Badge>,
) -> (Option<Rect>, Option<Rect>) {
    let m = s.theme.badge_metrics();
    let (a, e) = badge_pair_layout(r, s, &m, rect, top, start, end);
    if let (Some(at), Some(b)) = (a, start) {
        badge(r, p, s, &m, at, b);
    }
    if let (Some(at), Some(b)) = (e, end) {
        badge(r, p, s, &m, at, b);
    }
    (a, e)
}
