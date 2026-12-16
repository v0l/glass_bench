use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextAlign, TextStyle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    Previous,
    Next,
    SkipBack,
    SkipForward,
    Volume,
    Muted,
    Waveform,
    Captions,
    Quality,
    Speed,
    Fit,
    Fill,
    Info,
    Check,
    Like,
    Liked,
}

pub const ICONS: [Icon; 18] = [
    Icon::Play,
    Icon::Pause,
    Icon::Previous,
    Icon::Next,
    Icon::SkipBack,
    Icon::SkipForward,
    Icon::Volume,
    Icon::Muted,
    Icon::Waveform,
    Icon::Captions,
    Icon::Quality,
    Icon::Speed,
    Icon::Fit,
    Icon::Fill,
    Icon::Info,
    Icon::Check,
    Icon::Like,
    Icon::Liked,
];

#[derive(Clone, Copy)]
enum Dir {
    Left,
    Right,
}

fn wedge(p: &mut Painter, x: f32, cy: f32, w: f32, h: f32, dir: Dir, color: Color) {
    let slices = 14usize;
    let sw = w / slices as f32;
    for i in 0..slices {
        let t = (i as f32 + 0.5) / slices as f32;
        let frac = match dir {
            Dir::Right => 1.0 - t,
            Dir::Left => t,
        };
        let sh = h * frac;
        p.fill(
            Rect::new(x + i as f32 * sw, cy - sh * 0.5, sw + 0.6, sh),
            0.0,
            color,
        );
    }
}

fn bar(p: &mut Painter, x: f32, cy: f32, w: f32, h: f32, color: Color) {
    p.fill(Rect::new(x, cy - h * 0.5, w, h), w * 0.4, color);
}

fn heart(p: &mut Painter, cx: f32, cy: f32, filled: bool, color: Color) {
    let r = 7.5;
    let stroke = 2.5;
    let lobe_y = cy - 6.0;
    let left = (cx - r + 0.5, lobe_y);
    let right = (cx + r - 0.5, lobe_y);
    let tip = (cx, cy + 13.0);
    let lobe = |c: (f32, f32)| Rect::new(c.0 - r, c.1 - r, r * 2.0, r * 2.0);
    if filled {
        p.fill(lobe(left), r, color);
        p.fill(lobe(right), r, color);
        let rows = 16usize;
        let top = lobe_y + 1.0;
        let span = tip.1 - top;
        for i in 0..rows {
            let t = i as f32 / rows as f32;
            let half = (r * 2.0 - 0.5) * (1.0 - t);
            let y = top + span * t;
            p.fill(
                Rect::new(cx - half, y, half * 2.0, span / rows as f32 + 0.6),
                0.0,
                color,
            );
        }
    } else {
        p.ring(lobe(left), r, stroke, color);
        p.ring(lobe(right), r, stroke, color);
        let edge = r * core::f32::consts::FRAC_1_SQRT_2;
        p.line((left.0 - edge, left.1 + edge), tip, stroke, color);
        p.line((right.0 + edge, right.1 + edge), tip, stroke, color);
    }
}

fn glyph(p: &mut Painter, rect: Rect, text: &str, size: f32, weight: u16, color: Color) {
    p.text(
        rect.x,
        rect.y + (rect.h - size * 1.25) * 0.5,
        text,
        TextStyle::new(size, weight, color)
            .width(rect.w)
            .align(TextAlign::Center)
            .lines(1),
    );
}

pub fn icon(p: &mut Painter, rect: Rect, which: Icon, text: &str, weight: u16, color: Color) {
    let (cx, cy) = rect.center();
    match which {
        Icon::Play => wedge(p, cx - 8.0, cy, 22.0, 26.0, Dir::Right, color),
        Icon::Pause => {
            bar(p, cx - 9.0, cy, 6.0, 24.0, color);
            bar(p, cx + 3.0, cy, 6.0, 24.0, color);
        }
        Icon::Previous => {
            bar(p, cx - 14.0, cy, 4.0, 22.0, color);
            wedge(p, cx - 8.0, cy, 22.0, 22.0, Dir::Left, color);
        }
        Icon::Next => {
            wedge(p, cx - 14.0, cy, 22.0, 22.0, Dir::Right, color);
            bar(p, cx + 10.0, cy, 4.0, 22.0, color);
        }
        Icon::SkipBack => {
            wedge(p, cx - 26.0, cy, 14.0, 18.0, Dir::Left, color);
            glyph(
                p,
                Rect::new(cx - 10.0, rect.y, 36.0, rect.h),
                text,
                22.0,
                weight,
                color,
            );
        }
        Icon::SkipForward => {
            glyph(
                p,
                Rect::new(cx - 26.0, rect.y, 36.0, rect.h),
                text,
                22.0,
                weight,
                color,
            );
            wedge(p, cx + 12.0, cy, 14.0, 18.0, Dir::Right, color);
        }
        Icon::Volume | Icon::Muted => {
            p.fill(Rect::new(cx - 16.0, cy - 6.0, 8.0, 12.0), 1.5, color);
            wedge(p, cx - 9.0, cy, 14.0, 26.0, Dir::Left, color);
            if which == Icon::Muted {
                p.fill(Rect::new(cx + 10.0, cy - 1.5, 14.0, 3.0), 1.5, color);
            } else {
                p.ring(Rect::new(cx + 4.0, cy - 8.0, 16.0, 16.0), 8.0, 2.5, color);
                p.ring(Rect::new(cx, cy - 13.0, 26.0, 26.0), 13.0, 2.5, color);
            }
        }
        Icon::Waveform => {
            for (i, h) in [10.0, 22.0, 30.0, 18.0, 26.0, 12.0].iter().enumerate() {
                bar(p, cx - 21.0 + i as f32 * 8.0, cy, 4.0, *h, color);
            }
        }
        Icon::Captions => {
            p.ring(Rect::new(cx - 20.0, cy - 14.0, 40.0, 28.0), 6.0, 2.5, color);
            bar(p, cx - 13.0, cy - 2.0, 12.0, 4.0, color);
            bar(p, cx + 3.0, cy - 2.0, 10.0, 4.0, color);
            bar(p, cx - 13.0, cy + 6.0, 8.0, 4.0, color);
            bar(p, cx - 1.0, cy + 6.0, 14.0, 4.0, color);
        }
        Icon::Quality => glyph(p, rect, text, 26.0, weight, color),
        Icon::Speed => glyph(p, rect, text, 24.0, weight, color),
        Icon::Fit | Icon::Fill => {
            p.ring(Rect::new(cx - 20.0, cy - 13.0, 40.0, 26.0), 4.0, 2.5, color);
            let inner = if which == Icon::Fit {
                Rect::new(cx - 11.0, cy - 7.0, 22.0, 14.0)
            } else {
                Rect::new(cx - 16.0, cy - 9.0, 32.0, 18.0)
            };
            p.fill(inner, 2.0, color);
        }
        Icon::Info => {
            let r = Rect::new(cx - 15.0, cy - 15.0, 30.0, 30.0);
            p.ring(r, 15.0, 2.5, color);
            glyph(p, r, "i", 22.0, weight, color);
        }
        Icon::Like => heart(p, cx, cy, false, color),
        Icon::Liked => heart(p, cx, cy, true, color),
        Icon::Check => {
            let s = rect.w.min(rect.h) / 220.0;
            let at = |dx: f32, dy: f32| (rect.x + dx * s, rect.y + dy * s);
            let corner = at(92.0, 148.0);
            let dots = |p: &mut Painter, from: (f32, f32), to: (f32, f32), n: usize| {
                for i in 0..=n {
                    let k = i as f32 / n as f32;
                    let x = from.0 + (to.0 - from.0) * k;
                    let y = from.1 + (to.1 - from.1) * k;
                    let d = 16.0 * s;
                    p.fill(Rect::new(x - d * 0.5, y - d * 0.5, d, d), d * 0.5, color);
                }
            };
            dots(p, at(58.0, 112.0), corner, 8);
            dots(p, corner, at(166.0, 70.0), 14);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glass_bench_core::prelude::*;
    use glass_bench_render::{Gpu, Renderer};

    use super::*;

    fn renderer() -> Renderer {
        Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap()
    }

    fn drawn(which: Icon, text: &str) -> (usize, Vec<String>) {
        let mut p = Painter::new(200.0, 100.0);
        icon(
            &mut p,
            Rect::new(50.0, 20.0, 88.0, 56.0),
            which,
            text,
            700,
            Color::WHITE,
        );
        (p.item_count(), p.text_runs())
    }

    #[test]
    fn every_icon_draws_something() {
        for i in ICONS {
            assert!(drawn(i, "x").0 > 0, "{i:?}");
        }
    }

    #[test]
    fn the_check_draws_the_same_dots_at_any_size() {
        let extent = |side: f32| {
            let mut p = Painter::new(400.0, 400.0);
            let rect = Rect::new(50.0, 50.0, side, side);
            icon(&mut p, rect, Icon::Check, "", 700, Color::WHITE);
            p.item_count()
        };
        assert_eq!(extent(110.0), extent(220.0));
        assert_eq!(extent(220.0), 8 + 1 + 14 + 1);
    }

    #[test]
    fn the_icons_that_carry_a_label_draw_it_and_the_others_do_not() {
        for i in ICONS {
            let carries = matches!(
                i,
                Icon::SkipBack | Icon::SkipForward | Icon::Quality | Icon::Speed
            );
            let runs = drawn(i, "10").1;
            if carries {
                assert_eq!(runs, vec!["10".to_string()], "{i:?}");
            } else if i == Icon::Info {
                assert_eq!(runs, vec!["i".to_string()], "{i:?}");
            } else {
                assert!(runs.is_empty(), "{i:?} {runs:?}");
            }
        }
    }

    #[test]
    fn muted_replaces_the_sound_waves_with_a_bar() {
        let on = drawn(Icon::Volume, "").0;
        let off = drawn(Icon::Muted, "").0;
        assert!(on != off);
    }

    #[test]
    fn fit_and_fill_draw_inner_boxes_of_different_size() {
        let lit = |which: Icon| {
            let mut r = renderer();
            let mut p = Painter::new(200.0, 100.0);
            icon(
                &mut p,
                Rect::new(50.0, 20.0, 88.0, 56.0),
                which,
                "",
                700,
                Color::WHITE,
            );
            r.render(&p).unwrap();
            let (_, _, px) = r.read_rgba().unwrap();
            px.as_chunks::<4>().0.iter().filter(|c| c[0] > 200).count()
        };
        assert!(lit(Icon::Fill) > lit(Icon::Fit));
    }

    #[test]
    fn a_play_wedge_and_a_pause_differ() {
        assert!(drawn(Icon::Play, "").0 != drawn(Icon::Pause, "").0);
    }

    #[test]
    fn liked_fills_the_heart_that_like_only_outlines() {
        let lit = |which: Icon| {
            let mut r = renderer();
            let mut p = Painter::new(200.0, 100.0);
            icon(
                &mut p,
                Rect::new(50.0, 20.0, 88.0, 56.0),
                which,
                "",
                700,
                Color::WHITE,
            );
            r.render(&p).unwrap();
            let (w, _, px) = r.read_rgba().unwrap();
            let at = |x: usize, y: usize| px[(y * w as usize + x) * 4];
            let total = px.as_chunks::<4>().0.iter().filter(|c| c[0] > 200).count();
            (total, at(94, 48))
        };
        let (outline, outline_centre) = lit(Icon::Like);
        let (filled, filled_centre) = lit(Icon::Liked);
        assert!(outline > 0);
        assert!(filled > outline, "{filled} <= {outline}");
        assert!(outline_centre < 100, "{outline_centre}");
        assert!(filled_centre > 200, "{filled_centre}");
    }
}
