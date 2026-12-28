use glass_bench_core::dialog::Dialog;
use glass_bench_core::prelude::*;
use glass_bench_core::router::Hits;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextAlign};

use crate::components::{glass, pill_focus};
use crate::input::TextMeasure;
use crate::theme::{PanelTokens, Skin, Theme};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelFrame {
    pub outer: Rect,
    pub inner: Rect,
    pub title: Rect,
    pub pad: f32,
}

pub fn panel_frame(area: Rect, width: f32, height: f32, title_h: f32) -> PanelFrame {
    panel_frame_with(&Theme::cinema().panel, area, width, height, title_h)
}

pub fn panel_frame_with(
    t: &PanelTokens,
    area: Rect,
    width: f32,
    height: f32,
    title_h: f32,
) -> PanelFrame {
    let w = width.min(area.w - t.margin).max(t.min_w);
    let h = height.min(area.h - t.margin).max(t.min_h);
    let outer = Rect::new(
        area.x + (area.w - w) * 0.5,
        area.y + (area.h - h) * 0.5,
        w,
        h,
    );
    let pad = (w * t.pad_share).clamp(t.pad_min, t.pad_min + t.pad_grow);
    PanelFrame {
        outer,
        inner: Rect::new(
            outer.x + pad,
            outer.y + pad + title_h,
            outer.w - pad * 2.0,
            outer.h - pad * 2.0 - title_h,
        ),
        title: Rect::new(outer.x + pad, outer.y + pad, outer.w - pad * 2.0, title_h),
        pad,
    }
}

pub fn scrim(p: &mut Painter, s: &Skin, area: Rect, amount: f32) {
    let amount = amount.clamp(0.0, 1.0);
    let blur = s.theme.panel.scrim_blur * amount;
    if blur > 0.0 {
        p.snapshot_backdrop();
        p.blurred_backdrop(area, 0.0, blur);
    }
    p.fill(area, 0.0, scrim_colour(&s.theme, amount));
    if blur > 0.0 {
        p.snapshot_backdrop();
    }
}

pub fn scrim_colour(t: &Theme, amount: f32) -> Color {
    t.panel
        .scrim_color
        .unwrap_or(t.ink)
        .alpha(t.panel.scrim_alpha * amount.clamp(0.0, 1.0))
}

pub fn panel(p: &mut Painter, s: &Skin, f: &PanelFrame, title: Option<&str>) {
    let th = &s.theme;
    glass(p, s, f.outer, th.radii.panel, th.panel.glass_alpha);
    crate::components::wash(
        p,
        f.outer,
        th.radii.panel,
        th.panel.wash_from,
        th.panel.wash_to,
        th.panel.wash_angle,
        th.panel.wash_alpha,
    );
    if let Some(t) = title {
        let size = th.type_scale.title * th.panel.dialog_title_scale;
        p.text(
            f.title.x,
            f.title.y + (f.title.h - size * th.type_scale.line_height) * 0.5,
            t,
            th.type_scale
                .style(size, th.type_scale.bold, s.paper(th.panel.title_alpha))
                .width(f.title.w)
                .lines(1),
        );
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DialogLayout {
    pub frame: PanelFrame,
    pub body: Rect,
    pub buttons: Vec<Rect>,
    pub stacked: bool,
}

pub fn dialog_layout(m: &mut dyn TextMeasure, s: &Skin, d: &Dialog, area: Rect) -> DialogLayout {
    let m = &mut s.theme.type_scale.measure(m);
    let th = &s.theme;
    let btn_h = th.spacing.button_height.max(th.spacing.min_target);
    let size = th.type_scale.button;
    let gap = th.panel.gap;
    let widths: Vec<f32> = d
        .buttons
        .iter()
        .map(|b| m.width(b, size, th.type_scale.bold) + th.spacing.button_pad * 2.0)
        .collect();
    let row_w: f32 = widths.iter().sum::<f32>() + gap * (widths.len().saturating_sub(1)) as f32;
    let width = th.panel.dialog_max_w.min(area.w - th.panel.margin);
    let stacked = row_w > width * th.panel.dialog_stack_share - th.panel.dialog_stack_slack;
    let body_h = th.type_scale.hint * th.type_scale.line_height * th.panel.dialog_body_lines;
    let btn_block = if stacked {
        (btn_h + gap) * d.buttons.len() as f32
    } else {
        btn_h
    };
    let title_h = th.type_scale.title * th.panel.dialog_title_scale * th.type_scale.line_height;
    let height = title_h + body_h + btn_block + th.panel.dialog_chrome;
    let frame = panel_frame_with(&th.panel, area, width, height, title_h);
    let body = Rect::new(
        frame.inner.x,
        frame.inner.y + th.panel.dialog_body_dy,
        frame.inner.w,
        body_h,
    );
    let mut buttons = Vec::new();
    if stacked {
        let mut y = body.bottom() + th.panel.dialog_stack_gap;
        for _ in &d.buttons {
            buttons.push(Rect::new(frame.inner.x, y, frame.inner.w, btn_h));
            y += btn_h + gap;
        }
    } else {
        let mut x = frame.inner.right() - row_w;
        let y = frame.inner.bottom() - btn_h;
        for w in &widths {
            buttons.push(Rect::new(x, y, *w, btn_h));
            x += w + gap;
        }
    }
    DialogLayout {
        frame,
        body,
        buttons,
        stacked,
    }
}

pub fn register_dialog(hits: &mut Hits, l: &DialogLayout) {
    for (i, r) in l.buttons.iter().enumerate() {
        hits.item(*r, None, 0, i);
    }
}

pub fn dialog(p: &mut Painter, s: &Skin, d: &Dialog, l: &DialogLayout, focus: f32) {
    let th = &s.theme;
    scrim(p, s, Rect::new(-10000.0, -10000.0, 20000.0, 20000.0), 1.0);
    panel(p, s, &l.frame, Some(&d.title));
    p.text(
        l.body.x,
        l.body.y,
        &d.body,
        th.type_scale
            .style(
                th.type_scale.hint,
                th.type_scale.regular,
                s.paper(th.panel.body_alpha),
            )
            .width(l.body.w),
    );
    for (i, r) in l.buttons.iter().enumerate() {
        let f = if i == d.focus() { focus } else { 0.0 };
        pill_focus(
            p,
            s,
            *r,
            r.h * 0.5,
            f,
            th.panel.button_fill,
            th.focus.button_glow_blur * th.panel.button_glow_share,
        );
        let ink = s
            .paper(th.panel.button_label_alpha)
            .mix(th.ink, if s.pointer { 0.0 } else { f });
        let size = th.type_scale.button;
        p.text(
            r.x,
            r.y + (r.h - size * th.type_scale.line_height) * 0.5,
            &d.buttons[i],
            th.type_scale
                .style(size, th.type_scale.bold, ink)
                .width(r.w)
                .lines(1)
                .align(TextAlign::Center),
        );
    }
}
