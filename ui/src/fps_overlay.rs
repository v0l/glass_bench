use glass_bench_core::Rect;
use glass_bench_core::frame_clock::FrameStats;
use glass_bench_core::prelude::*;
use glass_bench_paint::{Painter, TextAlign, TextStyle};

use crate::theme::{Skin, corner};

const PLATE_CHARS: f32 = 11.0;
const CHAR_EM: f32 = 0.62;
const PLATE_LINES: f32 = 2.0;
const LINE: f32 = 1.25;

pub fn fps_overlay_rect(s: &Skin, screen: Rect) -> Rect {
    let t = &s.theme;
    let size = t.type_scale.hint * 0.7;
    let pad = t.spacing.control_inset;
    let w = size * CHAR_EM * PLATE_CHARS + pad * 2.0;
    let h = size * LINE * PLATE_LINES + pad * 2.0;
    Rect::new(screen.x + screen.w - w - pad, screen.y + pad, w, h)
}

pub fn fps_overlay(p: &mut Painter, s: &Skin, screen: Rect, stats: Option<FrameStats>) {
    let t = &s.theme;
    let r = fps_overlay_rect(s, screen);
    let pad = t.spacing.control_inset;
    let size = t.type_scale.hint * 0.7;
    p.fill(r, corner(t.radii.skeleton, r.h * 0.5), s.ink(0.78));
    let (top, bottom) = match stats {
        Some(v) => (
            format!("{:.0} fps", v.fps),
            format!("{:.1} ms", v.average_ms),
        ),
        None => ("- fps".to_string(), "- ms".to_string()),
    };
    let lead = size * LINE;
    let style = |weight: u16, alpha: f32| {
        TextStyle::new(size, weight, s.txt(alpha))
            .width(r.w - pad * 2.0)
            .lines(1)
            .align(TextAlign::Right)
    };
    p.text(
        r.x + pad,
        r.y + pad,
        &top,
        style(t.type_scale.bold, 0.95),
    );
    p.text(
        r.x + pad,
        r.y + pad + lead,
        &bottom,
        style(t.type_scale.regular, 0.7),
    );
}
