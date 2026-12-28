#[cfg(not(feature = "std"))]
use glass_bench_core::prelude::F32Math;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextAlign, TextureId, cover_uv};

use crate::components::pill_focus;
use crate::input::TextMeasure;
use crate::theme::{EpgTokens, Skin, read_default_theme};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EpgBlockSpec<'a> {
    pub title: &'a str,
    pub time: &'a str,
    pub progress: Option<f32>,
    pub empty: bool,
    pub focused: bool,
    pub focus: f32,
    pub clip: Rect,
}

pub fn epg_block(p: &mut Painter, s: &Skin, rect: Rect, spec: &EpgBlockSpec) {
    let t = &s.theme.epg;
    let radius = t.block_radius;
    let pad = t.block_pad;
    let rest = if spec.empty { t.rest_empty } else { t.rest };
    let lit = pill_focus(p, s, rect, radius, spec.focus, rest, 0.0) > 0.5;
    if spec.focus < 0.5 {
        let ring = if spec.focused {
            t.ring_focus
        } else {
            t.ring_rest
        };
        p.ring(rect, radius, t.ring_width, s.paper(ring));
    }
    let (ink, sub) = if lit {
        (s.theme.ink, s.theme.ink.alpha(t.sub_alpha))
    } else if spec.empty {
        (s.dim(), s.secondary())
    } else {
        (s.txt(t.title_alpha), s.secondary())
    };
    if let Some(f) = spec.progress {
        let bar = Rect::new(
            rect.x + pad,
            rect.bottom() - t.bar_bottom,
            (rect.w - pad * 2.0).max(0.0),
            t.bar_h,
        );
        if bar.w > t.bar_min_w {
            let (fg, bg) = if lit {
                (
                    s.theme.ink.alpha(t.bar_lit_alpha),
                    s.theme.ink.alpha(t.bar_lit_bg_alpha),
                )
            } else {
                (s.paper(t.bar_idle_alpha), s.paper(t.bar_idle_bg_alpha))
            };
            p.fill(bar, t.bar_radius, bg);
            let w = (bar.w * f.clamp(0.0, 1.0)).max(if f > 0.0 { bar.h } else { 0.0 });
            if w > 0.0 {
                p.fill(
                    Rect::new(bar.x, bar.y, w.min(bar.w), bar.h),
                    t.bar_radius,
                    fg,
                );
            }
        }
    }
    if rect.w < t.min_text_w || rect.bottom() <= spec.clip.y || rect.y >= spec.clip.bottom() {
        return;
    }
    let tw = rect.w - pad * 2.0;
    let ty = &s.theme.type_scale;
    p.text(
        rect.x + pad,
        rect.y + t.title_dy,
        spec.title,
        ty.style(t.title_size, ty.bold, ink).width(tw).lines(1),
    );
    if !spec.time.is_empty() && rect.w >= t.min_time_w {
        p.text(
            rect.x + pad,
            rect.y + t.time_dy,
            spec.time,
            ty.style(t.time_size, ty.regular, sub).width(tw).lines(1),
        );
    }
}

fn tick_inset(s: &Skin) -> f32 {
    s.theme.spacing.control_inset * 2.0
}

pub fn epg_time_tick(p: &mut Painter, s: &Skin, x: f32, y: f32, label: &str, label_fits: bool) {
    let t = &s.theme.epg;
    if label_fits {
        p.text(
            x + tick_inset(s),
            y + t.tick_label_dy,
            label,
            s.theme
                .type_scale
                .style(
                    t.tick_label_size,
                    s.theme.type_scale.medium,
                    s.txt(t.tick_label_alpha),
                )
                .lines(1),
        );
    }
    p.fill(
        Rect::new(x, y + t.tick_top, t.tick_w, t.tick_h),
        0.0,
        s.paper(t.tick_paper_alpha),
    );
}

pub fn epg_time_tick_within(
    p: &mut Painter,
    s: &Skin,
    m: &mut dyn TextMeasure,
    x: f32,
    y: f32,
    label: &str,
    right_limit: f32,
) {
    let m = &mut s.theme.type_scale.measure(m);
    let t = &s.theme.epg;
    let inset = tick_inset(s);
    let w = m
        .width(label, t.tick_label_size, s.theme.type_scale.medium)
        .ceil()
        + inset;
    let (lx, align) = if x + inset + w <= right_limit {
        (x + inset, TextAlign::Left)
    } else {
        (x - inset - w, TextAlign::Right)
    };
    p.text(
        lx,
        y + t.tick_label_dy,
        label,
        s.theme
            .type_scale
            .style(
                t.tick_label_size,
                s.theme.type_scale.medium,
                s.txt(t.tick_label_alpha),
            )
            .width(w)
            .lines(1)
            .align(align),
    );
    p.fill(
        Rect::new(x, y + t.tick_top, t.tick_w, t.tick_h),
        0.0,
        s.paper(t.tick_paper_alpha),
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelLogo {
    pub tex: TextureId,
    pub size: (u32, u32),
    pub fade: f32,
    pub plate: Color,
}

pub fn logo_inner(rect: Rect) -> Rect {
    read_default_theme(|th| logo_inner_themed(rect, &th.epg))
}

pub fn logo_inner_themed(rect: Rect, t: &EpgTokens) -> Rect {
    Rect::new(
        rect.x + t.logo_inset,
        rect.y + t.logo_inset,
        rect.w - t.logo_inset * 2.0,
        rect.h - t.logo_inset * 2.0,
    )
}

pub fn channel_logo(p: &mut Painter, rect: Rect, logo: &ChannelLogo, tint: Color) {
    read_default_theme(|th| channel_logo_themed(p, rect, logo, tint, &th.epg))
}

fn channel_logo_themed(
    p: &mut Painter,
    rect: Rect,
    logo: &ChannelLogo,
    tint: Color,
    t: &EpgTokens,
) {
    p.fill(rect, t.logo_radius, logo.plate.alpha(logo.fade));
    let uv = cover_uv(logo.size, 1.0, (0.5, 0.5));
    p.image(
        logo.tex,
        logo_inner_themed(rect, t),
        t.logo_image_radius,
        uv,
        tint.alpha(logo.fade),
    );
}

pub fn text_underline(p: &mut Painter, s: &Skin, rect: Rect) {
    p.fill(rect, rect.h * 0.5, s.txt(s.theme.epg.underline_alpha));
}

pub fn epg_now_line(p: &mut Painter, x: f32, top: f32, bottom: f32, color: Color) {
    read_default_theme(|th| epg_now_line_themed(p, x, top, bottom, color, &th.epg))
}

fn epg_now_line_themed(
    p: &mut Painter,
    x: f32,
    top: f32,
    bottom: f32,
    color: Color,
    t: &EpgTokens,
) {
    p.fill(
        Rect::new(
            x - t.now_w * 0.5,
            top + t.now_top,
            t.now_w,
            (bottom - top - t.now_top).max(t.now_min_h),
        ),
        t.now_radius,
        color.alpha(t.now_alpha),
    );
    p.fill(
        Rect::new(x - t.now_head_w * 0.5, top, t.now_head_w, t.now_head_h),
        t.now_head_radius,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use glass_bench_core::prelude::*;

    fn skin() -> Skin {
        Skin::new(Theme::cinema())
    }

    fn spec(title: &str) -> EpgBlockSpec<'_> {
        EpgBlockSpec {
            title,
            time: "20:00 to 21:00",
            progress: None,
            empty: false,
            focused: false,
            focus: 0.0,
            clip: Rect::new(0.0, 0.0, 2000.0, 2000.0),
        }
    }

    fn items(f: impl FnOnce(&mut Painter)) -> usize {
        let mut p = Painter::new(2000.0, 400.0);
        f(&mut p);
        p.item_count()
    }

    fn runs(rect: Rect, sp: &EpgBlockSpec) -> Vec<String> {
        let mut p = Painter::new(2000.0, 400.0);
        epg_block(&mut p, &skin(), rect, sp);
        p.text_runs()
    }

    #[test]
    fn a_wide_block_shows_title_and_time_a_narrow_one_only_the_title() {
        let wide = runs(Rect::new(0.0, 0.0, 400.0, 76.0), &spec("News"));
        assert_eq!(wide, vec!["News".to_string(), "20:00 to 21:00".to_string()]);
        let mid = runs(Rect::new(0.0, 0.0, 100.0, 76.0), &spec("News"));
        assert_eq!(mid, vec!["News".to_string()]);
        let thin = runs(Rect::new(0.0, 0.0, 50.0, 76.0), &spec("News"));
        assert!(thin.is_empty());
    }

    #[test]
    fn a_block_outside_the_clip_draws_no_text() {
        let mut s = spec("News");
        s.clip = Rect::new(0.0, 500.0, 2000.0, 100.0);
        assert!(runs(Rect::new(0.0, 0.0, 400.0, 76.0), &s).is_empty());
    }

    #[test]
    fn progress_adds_a_track_and_a_fill_and_none_adds_nothing() {
        let r = Rect::new(0.0, 0.0, 400.0, 76.0);
        let plain = items(|p| epg_block(p, &skin(), r, &spec("News")));
        let mut s = spec("News");
        s.progress = Some(0.5);
        let with = items(|p| epg_block(p, &skin(), r, &s));
        assert_eq!(with, plain + 2);
        s.progress = Some(0.0);
        let zero = items(|p| epg_block(p, &skin(), r, &s));
        assert_eq!(zero, plain + 1);
    }

    #[test]
    fn a_focused_block_fills_brighter_and_loses_its_resting_ring() {
        let r = Rect::new(0.0, 0.0, 400.0, 76.0);
        let rest = items(|p| epg_block(p, &skin(), r, &spec("News")));
        let mut s = spec("News");
        s.focus = 1.0;
        s.focused = true;
        let lit = items(|p| epg_block(p, &skin(), r, &s));
        assert!(lit != rest);
    }

    #[test]
    fn a_logo_draws_a_plate_and_an_image_inset_by_four() {
        let rect = Rect::new(10.0, 10.0, 64.0, 64.0);
        let logo = ChannelLogo {
            tex: TextureId::WHITE,
            size: (200, 100),
            fade: 1.0,
            plate: Color::WHITE,
        };
        let mut p = Painter::new(200.0, 200.0);
        channel_logo(&mut p, rect, &logo, Color::WHITE);
        assert_eq!(p.item_count(), 2);
        let draws = p.image_draws();
        assert_eq!(draws.len(), 1);
        assert_eq!(draws[0].1, Rect::new(14.0, 14.0, 56.0, 56.0));
    }

    #[test]
    fn a_wide_logo_is_cropped_to_cover_not_stretched() {
        let rect = Rect::new(0.0, 0.0, 64.0, 64.0);
        let logo = ChannelLogo {
            tex: TextureId::WHITE,
            size: (200, 100),
            fade: 1.0,
            plate: Color::WHITE,
        };
        let mut p = Painter::new(100.0, 100.0);
        channel_logo(&mut p, rect, &logo, Color::WHITE);
        let uv = p.image_draws()[0].2;
        assert!((uv.w - 0.5).abs() < 0.001 && (uv.h - 1.0).abs() < 0.001);
        assert!((uv.x - 0.25).abs() < 0.001);
    }

    #[test]
    fn a_square_logo_shows_whole() {
        let rect = Rect::new(0.0, 0.0, 64.0, 64.0);
        let logo = ChannelLogo {
            tex: TextureId::WHITE,
            size: (96, 96),
            fade: 1.0,
            plate: Color::WHITE,
        };
        let mut p = Painter::new(100.0, 100.0);
        channel_logo(&mut p, rect, &logo, Color::WHITE);
        let uv = p.image_draws()[0].2;
        assert_eq!((uv.x, uv.y, uv.w, uv.h), (0.0, 0.0, 1.0, 1.0));
    }

    #[test]
    fn an_underline_is_one_rounded_bar_in_the_text_colour() {
        let mut p = Painter::new(100.0, 100.0);
        text_underline(&mut p, &skin(), Rect::new(10.0, 10.0, 40.0, 3.0));
        assert_eq!(p.item_count(), 1);
    }

    #[test]
    fn a_tick_draws_its_rule_and_the_label_only_when_it_fits() {
        let with = items(|p| epg_time_tick(p, &skin(), 100.0, 50.0, "20:00", true));
        let without = items(|p| epg_time_tick(p, &skin(), 100.0, 50.0, "20:00", false));
        assert_eq!(with, without + 1);
    }

    struct Wide;

    impl TextMeasure for Wide {
        fn width(&mut self, text: &str, size: f32, _weight: u16) -> f32 {
            text.chars().count() as f32 * size * 0.6
        }
    }

    #[test]
    fn a_tick_near_the_right_limit_puts_its_label_left_of_the_rule() {
        let at = |limit: f32| {
            let mut p = Painter::new(500.0, 100.0);
            epg_time_tick_within(&mut p, &skin(), &mut Wide, 375.0, 50.0, "22:00", limit);
            p.items
                .iter()
                .find_map(|i| match i {
                    glass_bench_paint::Item::Text(t) => {
                        Some((t.x, t.style.align, t.style.max_width.unwrap()))
                    }
                    _ => None,
                })
                .unwrap()
        };
        let (open_x, open_align, _) = at(1000.0);
        assert!(open_x > 375.0 && open_align == TextAlign::Left);
        let (x, align, w) = at(390.0);
        assert!(x + w <= 375.0 && align == TextAlign::Right);
    }

    #[test]
    fn the_now_line_has_a_stem_and_a_head_and_never_collapses() {
        let n = items(|p| epg_now_line(p, 300.0, 100.0, 500.0, Color::WHITE));
        assert_eq!(n, 2);
        let short = items(|p| epg_now_line(p, 300.0, 100.0, 100.0, Color::WHITE));
        assert_eq!(short, 2);
    }
}
