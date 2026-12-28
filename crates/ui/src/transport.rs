use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextAlign, TextMeasurer};

use crate::components::focus_ring;
use crate::theme::{Skin, TransportTokens, read_default_theme};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipState {
    Rest,
    Open,
    Focus,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeekSpec<'a> {
    pub shown: f32,
    pub marks: &'a [f32],
    pub accent: Color,
    pub focus: bool,
}

pub fn seek_knob(track: Rect, shown: f32, focus: bool) -> Rect {
    read_default_theme(|th| seek_knob_themed(track, shown, focus, &th.transport))
}

pub fn seek_knob_themed(track: Rect, shown: f32, focus: bool, t: &TransportTokens) -> Rect {
    let r = if focus { t.knob_r_focus } else { t.knob_r };
    let x = track.x + track.w * shown.clamp(0.0, 1.0);
    Rect::new(x - r, track.y + track.h * 0.5 - r, r * 2.0, r * 2.0)
}

pub fn seek_bar(p: &mut Painter, s: &Skin, track: Rect, spec: &SeekSpec) -> Rect {
    let t = &s.theme.transport;
    let r = track.h * 0.5;
    p.fill(track, r, s.paper(t.track_alpha));
    let played = Rect::new(
        track.x,
        track.y,
        track.w * spec.shown.clamp(0.0, 1.0),
        track.h,
    );
    if played.w > 1.0 {
        p.fill(played, r, s.paper(t.played_alpha));
    }
    for m in spec.marks {
        if *m > t.mark_edge && *m < 1.0 - t.mark_edge {
            let cx = track.x + track.w * m;
            p.fill(
                Rect::new(
                    cx - t.mark_w * 0.5,
                    track.y - t.mark_lift,
                    t.mark_w,
                    track.h + t.mark_lift * 2.0,
                ),
                t.mark_radius,
                s.ink(t.mark_alpha),
            );
        }
    }
    let knob = seek_knob_themed(track, spec.shown, spec.focus, t);
    let kr = knob.w * 0.5;
    if spec.focus {
        p.glow(
            knob,
            kr,
            t.knob_glow_blur,
            spec.accent.alpha(t.knob_glow_alpha),
        );
    }
    p.fill(knob, kr, s.paper(1.0));
    if spec.focus {
        focus_ring(p, s, knob, kr, 1.0);
    }
    knob
}

#[allow(clippy::too_many_arguments)]
pub fn seek_times(
    p: &mut Painter,
    s: &Skin,
    track: Rect,
    left: &str,
    right: &str,
    size: f32,
    side_w: f32,
    gap: f32,
) {
    let th = &s.theme;
    let t = &th.transport;
    let y = track.y + track.h * 0.5 - size * th.type_scale.line_height * 0.5;
    p.text(
        track.x - side_w - gap,
        y,
        left,
        th.type_scale
            .style(size, th.type_scale.medium, s.txt(t.time_alpha))
            .width(side_w)
            .lines(1),
    );
    p.text(
        track.right() + gap,
        y,
        right,
        th.type_scale
            .style(size, th.type_scale.medium, s.txt(t.remain_alpha))
            .width(side_w)
            .align(TextAlign::Right)
            .lines(1),
    );
}

pub fn chip(p: &mut Painter, s: &Skin, rect: Rect, state: ChipState, accent: Color) {
    let th = &s.theme;
    let t = &th.transport;
    let r = rect.h * 0.5;
    match state {
        ChipState::Focus => {
            p.glow(
                rect,
                r,
                th.focus.button_glow_blur,
                accent.alpha(t.focus_glow_alpha),
            );
            p.fill(rect, r, s.paper(th.focus.fill));
            focus_ring(p, s, rect, r, 1.0);
        }
        ChipState::Open => p.fill(rect, r, accent.alpha(t.open_alpha)),
        ChipState::Rest if th.high_contrast => {
            p.fill(rect, r, s.ink(t.contrast_ink_alpha));
            p.ring(
                rect,
                r,
                t.contrast_ring_width,
                s.paper(t.contrast_ring_alpha),
            );
        }
        ChipState::Rest => {
            p.fill(rect, r, s.paper(t.rest_alpha));
            p.ring(rect, r, th.glass.ring_width, s.paper(t.rest_ring_alpha));
        }
    }
}

pub fn chip_ink(s: &Skin, state: ChipState) -> Color {
    match state {
        ChipState::Rest => s.paper(s.theme.transport.chip_ink_alpha),
        ChipState::Open => s.on_accent(s.theme.accent),
        ChipState::Focus => s.theme.ink,
    }
}

pub fn chip_label(p: &mut Painter, s: &Skin, rect: Rect, label: &str, size: f32, state: ChipState) {
    let th = &s.theme;
    p.text(
        rect.x,
        rect.y + (rect.h - size * th.type_scale.line_height) * 0.5,
        label,
        th.type_scale
            .style(size, th.type_scale.bold, chip_ink(s, state))
            .width(rect.w)
            .lines(1)
            .align(TextAlign::Center),
    );
}

pub fn level_bar(p: &mut Painter, s: &Skin, track: Rect, level: f32) {
    let r = track.h * 0.5;
    p.fill(track, r, s.ink(s.theme.transport.level_track_alpha));
    p.fill(
        Rect::new(track.x, track.y, track.w * level.clamp(0.0, 1.0), track.h),
        r,
        s.theme.ink,
    );
}

pub fn bubble_rect(track: Rect, above: f32, knob_x: f32, w: f32, h: f32, lift: f32) -> Rect {
    let x = (knob_x - w * 0.5).clamp(track.x, (track.right() - w).max(track.x));
    Rect::new(x, above - lift - h, w, h)
}

pub fn bubble(p: &mut Painter, s: &Skin, rect: Rect, label: &str, label_h: f32, size: f32) {
    let th = &s.theme;
    let t = &th.transport;
    p.shadow(
        rect,
        t.bubble_radius,
        t.bubble_shadow_blur,
        s.ink(t.bubble_shadow_alpha),
        0.0,
        t.bubble_shadow_dy,
    );
    p.fill(rect, t.bubble_radius, s.paper(t.bubble_fill_alpha));
    let y = rect.bottom() - label_h + (label_h - size * th.type_scale.line_height) * 0.5;
    p.text(
        rect.x,
        y,
        label,
        th.type_scale
            .style(size, th.type_scale.bold, s.theme.ink)
            .width(rect.w)
            .lines(1)
            .align(TextAlign::Center),
    );
}

#[derive(Clone, Copy, Debug)]
pub struct CaptionSpec<'a> {
    pub text: &'a str,
    pub size: f32,
    pub weight: u16,
    pub color: Color,
    pub x: f32,
    pub w: f32,
    pub bottom: f32,
    pub lines: usize,
    pub plate: f32,
}

pub fn caption_plate(text_w: f32, text_h: f32, x: f32, y: f32, w: f32) -> Rect {
    read_default_theme(|th| caption_plate_themed(text_w, text_h, x, y, w, &th.transport))
}

pub fn caption_plate_themed(
    text_w: f32,
    text_h: f32,
    x: f32,
    y: f32,
    w: f32,
    t: &TransportTokens,
) -> Rect {
    let pad = t.plate_pad;
    let tw = text_w.min(w);
    Rect::new(
        x + (w - tw) * 0.5 - pad,
        y - pad * 0.5,
        tw + pad * 2.0,
        text_h + pad,
    )
}

pub fn caption(
    r: &mut dyn TextMeasurer,
    p: &mut Painter,
    s: &Skin,
    spec: &CaptionSpec,
) -> Option<Rect> {
    if spec.text.is_empty() {
        return None;
    }
    let t = &s.theme.transport;
    let style = s
        .theme
        .type_scale
        .style(spec.size, spec.weight, spec.color)
        .width(spec.w)
        .lines(spec.lines)
        .align(TextAlign::Center);
    let m = r.measure_text(spec.text, &style);
    let y = spec.bottom - m.height;
    let plate = (spec.plate > t.plate_epsilon)
        .then(|| caption_plate_themed(m.width, m.height, spec.x, y, spec.w, t));
    if let Some(rect) = plate {
        p.fill(rect, t.plate_radius, s.theme.ink.alpha(spec.plate));
    }
    p.text(spec.x, y, spec.text, style);
    plate
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use glass_bench_core::prelude::*;

    fn skin() -> Skin {
        Skin::new(Theme::cinema())
    }

    fn spec(shown: f32, marks: &[f32], focus: bool) -> SeekSpec<'_> {
        SeekSpec {
            shown,
            marks,
            accent: Color::new(0.5, 0.6, 0.9, 1.0),
            focus,
        }
    }

    fn items(f: impl FnOnce(&mut Painter)) -> usize {
        let mut p = Painter::new(1000.0, 200.0);
        f(&mut p);
        p.item_count()
    }

    #[test]
    fn the_knob_sits_on_the_played_edge_and_grows_with_focus() {
        let track = Rect::new(100.0, 50.0, 800.0, 10.0);
        let rest = seek_knob(track, 0.25, false);
        let lit = seek_knob(track, 0.25, true);
        assert!((rest.x + rest.w * 0.5 - 300.0).abs() < 0.01);
        assert!((lit.x + lit.w * 0.5 - 300.0).abs() < 0.01);
        assert!(lit.w > rest.w);
        assert!((rest.y + rest.h * 0.5 - 55.0).abs() < 0.01);
    }

    #[test]
    fn the_knob_stays_on_the_track_for_any_position() {
        let track = Rect::new(0.0, 0.0, 400.0, 10.0);
        assert_eq!(seek_knob(track, -3.0, false).x + 12.0, 0.0);
        assert_eq!(seek_knob(track, 9.0, false).x + 12.0, 400.0);
    }

    #[test]
    fn marks_at_the_ends_are_not_drawn() {
        let track = Rect::new(0.0, 0.0, 400.0, 10.0);
        let none = items(|p| {
            seek_bar(p, &skin(), track, &spec(0.5, &[], false));
        });
        let ends = items(|p| {
            seek_bar(p, &skin(), track, &spec(0.5, &[0.0, 1.0], false));
        });
        let mid = items(|p| {
            seek_bar(p, &skin(), track, &spec(0.5, &[0.3, 0.6], false));
        });
        assert_eq!(none, ends);
        assert_eq!(mid, none + 2);
    }

    #[test]
    fn nothing_played_draws_no_played_bar() {
        let track = Rect::new(0.0, 0.0, 400.0, 10.0);
        let zero = items(|p| {
            seek_bar(p, &skin(), track, &spec(0.0, &[], false));
        });
        let half = items(|p| {
            seek_bar(p, &skin(), track, &spec(0.5, &[], false));
        });
        assert_eq!(half, zero + 1);
    }

    #[test]
    fn focus_lights_the_knob_with_a_glow_and_a_ring() {
        let track = Rect::new(0.0, 0.0, 400.0, 10.0);
        let rest = items(|p| {
            seek_bar(p, &skin(), track, &spec(0.5, &[], false));
        });
        let lit = items(|p| {
            seek_bar(p, &skin(), track, &spec(0.5, &[], true));
        });
        assert_eq!(lit, rest + 2);
    }

    #[test]
    fn times_sit_either_side_of_the_track() {
        let track = Rect::new(200.0, 50.0, 600.0, 10.0);
        let mut p = Painter::new(1000.0, 100.0);
        seek_times(&mut p, &skin(), track, "1:00", "-2:00", 26.0, 100.0, 12.0);
        assert_eq!(p.text_runs(), vec!["1:00".to_string(), "-2:00".to_string()]);
        let boxes = p.text_boxes();
        assert!((boxes[0].1 - 88.0).abs() < 0.01);
        assert!((boxes[1].1 - 812.0).abs() < 0.01);
    }

    #[test]
    fn a_focused_chip_has_a_glow_and_a_ring_an_open_chip_is_accent_and_rest_has_a_ring() {
        let rect = Rect::new(10.0, 10.0, 88.0, 56.0);
        let accent = Color::new(0.5, 0.6, 0.9, 1.0);
        let count = |state| {
            items(|p| {
                chip(p, &skin(), rect, state, accent);
            })
        };
        assert_eq!(count(ChipState::Rest), 2);
        assert_eq!(count(ChipState::Open), 1);
        assert_eq!(count(ChipState::Focus), 3);
    }

    #[test]
    fn a_resting_chip_is_inked_in_high_contrast() {
        let mut t = Theme::cinema();
        t.high_contrast = true;
        let hc = Skin::new(t);
        let rect = Rect::new(10.0, 10.0, 88.0, 56.0);
        let n = items(|p| chip(p, &hc, rect, ChipState::Rest, Color::WHITE));
        assert_eq!(n, 2);
        assert_eq!(chip_ink(&hc, ChipState::Focus), hc.theme.ink);
        assert_ne!(chip_ink(&hc, ChipState::Rest), hc.theme.ink);
    }

    #[test]
    fn a_chip_label_is_centred_in_its_chip() {
        let rect = Rect::new(10.0, 10.0, 88.0, 56.0);
        let mut p = Painter::new(200.0, 100.0);
        chip_label(&mut p, &skin(), rect, "Subs", 26.0, ChipState::Rest);
        assert_eq!(p.text_runs(), vec!["Subs".to_string()]);
        let b = p.text_boxes();
        assert!((b[0].1 - rect.x).abs() < 0.01);
        assert!(b[0].2 > rect.y && b[0].2 < rect.bottom());
    }

    #[test]
    fn the_level_bar_fills_to_the_level_and_clamps() {
        let track = Rect::new(0.0, 0.0, 100.0, 4.0);
        let n = |l| items(|p| level_bar(p, &skin(), track, l));
        assert_eq!(n(0.5), 2);
        assert_eq!(n(7.0), n(1.0));
    }

    #[test]
    fn a_caption_plate_is_centred_on_the_text_with_padding() {
        let r = caption_plate(400.0, 60.0, 100.0, 300.0, 800.0);
        assert_eq!(r.x, 100.0 + 200.0 - 18.0);
        assert_eq!(r.w, 436.0);
        assert_eq!(r.y, 291.0);
        assert_eq!(r.h, 78.0);
    }

    #[test]
    fn a_caption_plate_never_exceeds_the_caption_width() {
        let r = caption_plate(2000.0, 60.0, 100.0, 300.0, 800.0);
        assert_eq!(r.w, 836.0);
        assert_eq!(r.x, 82.0);
    }

    #[test]
    fn the_bubble_follows_the_knob_and_stays_over_the_track() {
        let track = Rect::new(100.0, 400.0, 800.0, 10.0);
        let left = bubble_rect(track, 380.0, 100.0, 120.0, 56.0, 20.0);
        let right = bubble_rect(track, 380.0, 900.0, 120.0, 56.0, 20.0);
        let mid = bubble_rect(track, 380.0, 500.0, 120.0, 56.0, 20.0);
        assert_eq!(left.x, 100.0);
        assert_eq!(right.right(), 900.0);
        assert_eq!(mid.x, 440.0);
        assert_eq!(mid.bottom(), 360.0);
    }

    #[test]
    fn a_bubble_wider_than_the_track_pins_to_its_left_edge() {
        let track = Rect::new(100.0, 400.0, 80.0, 10.0);
        let r = bubble_rect(track, 380.0, 140.0, 200.0, 56.0, 20.0);
        assert_eq!(r.x, 100.0);
    }

    #[test]
    fn a_bubble_draws_its_label() {
        let mut p = Painter::new(300.0, 200.0);
        bubble(
            &mut p,
            &skin(),
            Rect::new(10.0, 10.0, 120.0, 56.0),
            "1:23",
            56.0,
            30.0,
        );
        assert_eq!(p.text_runs(), vec!["1:23".to_string()]);
    }
}
