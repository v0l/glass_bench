use glass_bench_core::flow::{Align, Dim, Edges, FlexStyle, Item, flex};
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextAlign, TextMeasurer};

use crate::theme::{HeaderBarMetrics, Skin};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderBarSlots {
    pub leading_w: f32,
    pub trailing_w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderBarLayout {
    pub bar: Rect,
    pub leading: Rect,
    pub centre: Rect,
    pub trailing: Rect,
}

pub fn header_bar_layout(
    m: &HeaderBarMetrics,
    area: Rect,
    slots: HeaderBarSlots,
) -> HeaderBarLayout {
    let bar = Rect::new(area.x, area.y, area.w, m.height.min(area.h.max(m.height)));
    let inner = Rect::new(bar.x + m.pad, bar.y, (bar.w - m.pad * 2.0).max(0.0), bar.h);
    let side = |w: f32| Item::auto(0.0, 0.0).width(Dim::Px(w));
    let cells = flex(
        inner,
        &FlexStyle::row().gap(m.gap).align_items(Align::Stretch),
        &[
            side(slots.leading_w),
            Item::auto(0.0, 0.0).grow(1.0).margin(Edges::all(0.0)),
            side(slots.trailing_w),
        ],
    );
    let c = cells[1];
    let w = c.w.min(m.centre_max_w);
    HeaderBarLayout {
        bar,
        leading: cells[0],
        centre: Rect::new(c.x + (c.w - w) * 0.5, c.y, w, c.h),
        trailing: cells[2],
    }
}

pub fn header_bar_fills(m: &HeaderBarMetrics, s: &Skin, bar: Rect) -> [Option<(Rect, Color)>; 2] {
    let rule = Rect::new(bar.x, bar.bottom() - m.rule_width, bar.w, m.rule_width);
    [
        (m.fill_alpha > 0.0).then(|| (bar, s.ink(m.fill_alpha))),
        (m.rule_alpha > 0.0).then(|| (rule, s.paper(m.rule_alpha))),
    ]
}

pub fn header_bar(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    s: &Skin,
    layout: &HeaderBarLayout,
    title: &str,
) {
    let th = &s.theme;
    let m = th.header_bar_metrics();
    for (rect, color) in header_bar_fills(&m, s, layout.bar).into_iter().flatten() {
        p.fill(rect, 0.0, color);
    }
    let style = th
        .type_scale
        .style(m.title_size, th.type_scale.bold, s.txt(m.title_alpha))
        .width(layout.centre.w)
        .align(TextAlign::Center)
        .lines(1);
    let h = r.measure_text(title, &style).height;
    p.text(
        layout.centre.x,
        layout.centre.y + (layout.centre.h - h) * 0.5,
        title,
        style,
    );
}
