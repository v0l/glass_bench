use alloc::string::String;
use alloc::vec::Vec;
use glass_bench_core::prelude::F32Math;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, Path, Polyline, TextAlign, TextStyle};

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
    External,
    Hamburger,
    Signal,
    PlayCircle,
    Film,
    Grid,
    Zap,
    Logo,
    Custom(CustomIcon),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CustomIcon(u32);

struct CustomEntry {
    name: String,
    path: Path,
    grid_w: f32,
    grid_h: f32,
}

static CUSTOM_ICONS: spin::RwLock<Vec<CustomEntry>> = spin::RwLock::new(Vec::new());

const CUSTOM_SIZE_OF_BOX: f32 = 0.6;

impl Icon {
    pub fn custom(
        name: &str,
        path: &str,
        grid_w: f32,
        grid_h: f32,
    ) -> Result<Icon, glass_bench_paint::PathError> {
        let parsed = Path::parse(path)?;
        let mut all = CUSTOM_ICONS.write();
        let index = match all.iter().position(|e| e.name == name) {
            Some(i) => {
                all[i] = CustomEntry {
                    name: name.into(),
                    path: parsed,
                    grid_w,
                    grid_h,
                };
                i
            }
            None => {
                all.push(CustomEntry {
                    name: name.into(),
                    path: parsed,
                    grid_w,
                    grid_h,
                });
                all.len() - 1
            }
        };
        Ok(Icon::Custom(CustomIcon(index as u32)))
    }

    pub fn named(name: &str) -> Option<Icon> {
        CUSTOM_ICONS
            .read()
            .iter()
            .position(|e| e.name == name)
            .map(|i| Icon::Custom(CustomIcon(i as u32)))
    }
}

fn custom(p: &mut Painter, rect: Rect, which: CustomIcon, color: Color) {
    let all = CUSTOM_ICONS.read();
    let Some(entry) = all.get(which.0 as usize) else {
        return;
    };
    let scale = (rect.w / entry.grid_w).min(rect.h / entry.grid_h) * CUSTOM_SIZE_OF_BOX;
    let (cx, cy) = rect.center();
    let origin = (
        cx - entry.grid_w * scale * 0.5,
        cy - entry.grid_h * scale * 0.5,
    );
    let lines: Vec<Polyline> = entry
        .path
        .flatten(p.flatten_tolerance() / scale)
        .iter()
        .map(|l| l.placed(scale, origin.0, origin.1))
        .collect();
    p.fill_path(&lines, color);
}

pub const ICON_EXTENT_W: f32 = 56.0;

pub const ICONS: [Icon; 26] = [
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
    Icon::External,
    Icon::Hamburger,
    Icon::Signal,
    Icon::PlayCircle,
    Icon::Film,
    Icon::Grid,
    Icon::Zap,
    Icon::Logo,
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

pub const HEART_PATH: &str = "M12 21C5 15 2 11.5 2 8.2 2 5.4 4.2 3.5 6.7 3.5c1.9 0 3.7 1 5.3 3 1.6-2 3.4-3 5.3-3C19.8 3.5 22 5.4 22 8.2 22 11.5 19 15 12 21z";
pub const HEART_GRID: f32 = 24.0;
pub const HEART_STROKE_UNITS: f32 = 2.0;
const HEART_SIZE_OF_BOX: f32 = 0.5;

static HEART: spin::Lazy<Path> = spin::Lazy::new(|| Path::parse(HEART_PATH).unwrap());

fn heart(p: &mut Painter, rect: Rect, filled: bool, color: Color) {
    let side = rect.w.min(rect.h) * HEART_SIZE_OF_BOX;
    let scale = side / HEART_GRID;
    let (cx, cy) = rect.center();
    let origin = (cx - side * 0.5, cy - side * 0.5);
    let lines: Vec<Polyline> = HEART
        .flatten(p.flatten_tolerance() / scale)
        .iter()
        .map(|l| l.placed(scale, origin.0, origin.1))
        .collect();
    let width = HEART_STROKE_UNITS * scale;
    if filled {
        p.fill_path(&lines, color);
    }
    p.stroke_path(&lines, width, color);
}

pub const LOGO_PATH: &str = "M32.7877 1.72093C32.3558 0.67677 31.3439 0 30.216 0H10.6802C10.6738 0 10.6673 0 10.6609 0C10.6545 0 10.648 0 10.6416 0C6.54235 0 3.21012 3.33229 3.21012 7.42513C3.21012 9.5779 4.13825 11.5824 5.70446 12.9746L0.812466 17.8667C0.0132476 18.666 -0.225229 19.8584 0.206607 20.8961C0.638443 21.9402 1.65036 22.617 2.77829 22.617H22.314C22.3205 22.617 22.3269 22.617 22.3398 22.617C22.3463 22.617 22.3527 22.617 22.3656 22.617C26.4584 22.617 29.7906 19.2847 29.7906 15.1919C29.7906 13.0391 28.8625 11.0346 27.2963 9.64236L32.1882 4.75028C32.981 3.95105 33.2195 2.75864 32.7877 1.72093Z";
pub const LOGO_GRID_W: f32 = 33.0;
pub const LOGO_GRID_H: f32 = 23.0;
const LOGO_WIDTH_OF_BOX: f32 = 0.6;

static LOGO: spin::Lazy<Path> = spin::Lazy::new(|| Path::parse(LOGO_PATH).unwrap());

fn logo(p: &mut Painter, rect: Rect, color: Color) {
    let scale = rect.w * LOGO_WIDTH_OF_BOX / LOGO_GRID_W;
    let (cx, cy) = rect.center();
    let origin = (
        cx - LOGO_GRID_W * scale * 0.5,
        cy - LOGO_GRID_H * scale * 0.5,
    );
    let lines: Vec<Polyline> = LOGO
        .flatten(p.flatten_tolerance() / scale)
        .iter()
        .map(|l| l.placed(scale, origin.0, origin.1))
        .collect();
    p.fill_path(&lines, color);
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
        Icon::Like => heart(p, rect, false, color),
        Icon::Liked => heart(p, rect, true, color),
        Icon::External => {
            let w = 2.5;
            p.fill(Rect::new(cx - 17.0, cy - 8.0, 20.0, w), 1.0, color);
            p.fill(Rect::new(cx - 17.0, cy + 13.0, 26.0, w), 1.0, color);
            p.fill(Rect::new(cx - 17.0, cy - 8.0, w, 23.5), 1.0, color);
            p.fill(Rect::new(cx + 6.5, cy + 3.0, w, 12.5), 1.0, color);
            p.fill(Rect::new(cx + 2.0, cy - 15.0, 16.0, w), 1.0, color);
            p.fill(Rect::new(cx + 15.5, cy - 15.0, w, 16.0), 1.0, color);
            let steps = 12;
            let d = 3.0;
            for i in 0..=steps {
                let k = i as f32 / steps as f32;
                let x = cx - 2.0 + k * 18.0;
                let y = cy + 2.0 - k * 16.0;
                p.fill(Rect::new(x - d * 0.5, y - d * 0.5, d, d), d * 0.5, color);
            }
        }
        Icon::Hamburger => {
            for dy in [-12.0, 0.0, 12.0] {
                bar(p, cx - 15.0, cy + dy, 30.0, 4.0, color);
            }
        }
        Icon::Signal => {
            p.fill(Rect::new(cx - 3.5, cy - 3.5, 7.0, 7.0), 3.5, color);
            p.ring(
                Rect::new(cx - 11.0, cy - 11.0, 22.0, 22.0),
                11.0,
                2.5,
                color,
            );
            p.ring(
                Rect::new(cx - 18.0, cy - 18.0, 36.0, 36.0),
                18.0,
                2.5,
                color,
            );
        }
        Icon::PlayCircle => {
            p.ring(
                Rect::new(cx - 20.0, cy - 20.0, 40.0, 40.0),
                20.0,
                2.5,
                color,
            );
            wedge(p, cx - 6.0, cy, 14.0, 18.0, Dir::Right, color);
        }
        Icon::Film => {
            p.ring(Rect::new(cx - 15.0, cy - 20.0, 30.0, 40.0), 5.0, 2.5, color);
            for dy in [-12.0, 0.0, 12.0] {
                p.fill(Rect::new(cx - 11.0, cy + dy - 2.0, 4.0, 4.0), 1.0, color);
                p.fill(Rect::new(cx + 7.0, cy + dy - 2.0, 4.0, 4.0), 1.0, color);
            }
        }
        Icon::Grid => {
            for dx in [-17.0, 3.0] {
                for dy in [-17.0, 3.0] {
                    p.ring(Rect::new(cx + dx, cy + dy, 14.0, 14.0), 3.0, 2.5, color);
                }
            }
        }
        Icon::Zap => {
            let slices = 12usize;
            for i in 0..slices {
                let t = (i as f32 + 0.5) / slices as f32;
                let half = F32Math::fract(t * 2.0);
                let (x0, w) = (cx + 2.0 - 12.0 * half, 10.0);
                let y = cy - 20.0 + t * 40.0;
                p.fill(Rect::new(x0, y, w, 40.0 / slices as f32 + 0.6), 0.0, color);
            }
        }
        Icon::Logo => logo(p, rect, color),
        Icon::Custom(which) => custom(p, rect, which, color),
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
        Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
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
    fn the_external_icon_stays_inside_its_box_and_differs_from_every_other_icon() {
        let box_ = Rect::new(50.0, 20.0, 88.0, 56.0);
        let mut r = renderer();
        let mut lit = |which: Icon| {
            let mut p = Painter::new(200.0, 100.0);
            icon(&mut p, box_, which, "", 700, Color::WHITE);
            r.render(&p).unwrap();
            let (w, _, px) = r.read_rgba().unwrap();
            let w = w as usize;
            px.as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, c)| c[0] > 128)
                .map(|(i, _)| ((i % w) as f32, (i / w) as f32))
                .collect::<Vec<_>>()
        };
        let ext = lit(Icon::External);
        assert!(ext.len() > 100, "{}", ext.len());
        for (x, y) in &ext {
            assert!(
                *x >= box_.x && *x <= box_.right() && *y >= box_.y && *y <= box_.bottom(),
                "({x}, {y}) is outside the icon box"
            );
        }
        for other in ICONS.iter().filter(|i| **i != Icon::External) {
            assert!(lit(*other) != ext, "{other:?} looks the same");
        }
    }

    #[test]
    fn every_browse_icon_stays_in_its_box_and_differs_from_every_other() {
        let box_ = Rect::new(50.0, 20.0, 88.0, 56.0);
        let mut r = renderer();
        let mut lit = |which: Icon| {
            let mut p = Painter::new(200.0, 100.0);
            icon(&mut p, box_, which, "", 700, Color::WHITE);
            r.render(&p).unwrap();
            let (w, _, px) = r.read_rgba().unwrap();
            let w = w as usize;
            px.as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, c)| c[0] > 128)
                .map(|(i, _)| ((i % w) as f32, (i / w) as f32))
                .collect::<Vec<_>>()
        };
        let browse = [
            Icon::Hamburger,
            Icon::Signal,
            Icon::PlayCircle,
            Icon::Film,
            Icon::Grid,
            Icon::Zap,
            Icon::Logo,
        ];
        for which in browse {
            let pixels = lit(which);
            assert!(pixels.len() > 100, "{which:?} {}", pixels.len());
            for (x, y) in &pixels {
                assert!(
                    *x >= box_.x && *x <= box_.right() && *y >= box_.y && *y <= box_.bottom(),
                    "{which:?} ({x}, {y}) is outside the icon box"
                );
            }
            for other in ICONS.iter().filter(|i| **i != which) {
                assert!(lit(*other) != pixels, "{which:?} looks like {other:?}");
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

    fn mask(which: Icon, size: u32) -> (usize, Vec<bool>) {
        let mut r = renderer();
        let side = (size * 2) as f32;
        let mut p = Painter::new(side, side);
        icon(
            &mut p,
            Rect::new(0.0, 0.0, side, side),
            which,
            "",
            700,
            Color::WHITE,
        );
        r.render(&p).unwrap();
        let (w, _, px) = r.read_rgba().unwrap();
        let lit = px.as_chunks::<4>().0.iter().map(|c| c[0] > 128).collect();
        (w as usize, lit)
    }

    fn unit(size: u32, u: f32) -> usize {
        (size as f32 + u / HEART_GRID * size as f32) as usize
    }

    #[test]
    fn the_outline_and_the_filled_heart_share_one_silhouette() {
        for size in [24u32, 48, 96] {
            let (w, outline) = mask(Icon::Like, size);
            let (_, filled) = mask(Icon::Liked, size);
            let h = outline.len() / w;
            let mut outside = vec![false; w * h];
            let mut stack: Vec<usize> = (0..w).chain((0..h).map(|y| y * w)).collect();
            while let Some(i) = stack.pop() {
                if outside[i] || outline[i] {
                    continue;
                }
                outside[i] = true;
                let (x, y) = (i % w, i / w);
                if x > 0 {
                    stack.push(i - 1);
                }
                if x + 1 < w {
                    stack.push(i + 1);
                }
                if y > 0 {
                    stack.push(i - w);
                }
                if y + 1 < h {
                    stack.push(i + w);
                }
            }
            let spill = (0..w * h).filter(|&i| outside[i] && filled[i]).count();
            assert_eq!(spill, 0, "{size}px filled heart leaves the outline");
            let interior = (0..w * h).filter(|&i| !outside[i] && !outline[i]).count();
            assert!(interior > 0, "{size}px outline encloses nothing");
            let filled_interior = (0..w * h)
                .filter(|&i| !outside[i] && !outline[i] && filled[i])
                .count();
            assert_eq!(filled_interior, interior, "{size}px fill misses the hole");
        }
    }

    #[test]
    fn the_outline_has_a_clear_hole_and_a_smooth_cleft() {
        for size in [24u32, 48, 96] {
            let (w, outline) = mask(Icon::Like, size);
            let (_, filled) = mask(Icon::Liked, size);
            let (cx, cy) = (unit(size, 0.0), unit(size, -1.5));
            assert!(!outline[cy * w + cx], "{size}px outline centre is drawn");
            assert!(filled[cy * w + cx], "{size}px filled centre is empty");
            let (kx, ky) = (unit(size, 0.0), unit(size, -9.0));
            assert!(!outline[ky * w + kx], "{size}px cleft is solid");
            assert!(!filled[ky * w + kx], "{size}px filled cleft is solid");
        }
    }

    #[test]
    fn one_path_feeds_both_hearts() {
        let mut a = Painter::new(100.0, 100.0);
        let mut b = Painter::new(100.0, 100.0);
        let r = Rect::new(0.0, 0.0, 100.0, 100.0);
        icon(&mut a, r, Icon::Like, "", 700, Color::WHITE);
        icon(&mut b, r, Icon::Liked, "", 700, Color::WHITE);
        assert!(a.item_count() > 0);
        assert!(b.item_count() > a.item_count());
        assert!(a.ring_rects().is_empty());
    }
}
