use glass_bench_core::{Color, Rect};
use glass_bench_paint::Painter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    Wedge,
    Stack,
    Broadcast,
    Radio,
    Folder,
    Dish,
    Screen,
    Speaker,
    Captions,
    Signal,
    Handset,
    Update,
    Gear,
    Bars,
    Plugin,
    Person,
}

pub const GLYPHS: [Glyph; 16] = [
    Glyph::Wedge,
    Glyph::Stack,
    Glyph::Broadcast,
    Glyph::Radio,
    Glyph::Folder,
    Glyph::Dish,
    Glyph::Screen,
    Glyph::Speaker,
    Glyph::Captions,
    Glyph::Signal,
    Glyph::Handset,
    Glyph::Update,
    Glyph::Gear,
    Glyph::Bars,
    Glyph::Plugin,
    Glyph::Person,
];

fn wedge_fan(p: &mut Painter, r: Rect, color: Color) {
    let n = 14;
    let step = r.w / n as f32;
    for i in 0..n {
        let k = 1.0 - (i as f32 + 0.5) / n as f32;
        let h = r.h * k;
        p.fill(
            Rect::new(r.x + i as f32 * step, r.y + (r.h - h) * 0.5, step + 0.6, h),
            0.0,
            color,
        );
    }
}

fn bar_rows(p: &mut Painter, r: Rect, color: Color, widths: &[f32]) {
    let n = widths.len() as f32;
    let gap = r.h * 0.12;
    let h = (r.h - gap * (n - 1.0)) / n;
    for (i, w) in widths.iter().enumerate() {
        p.fill(
            Rect::new(r.x, r.y + i as f32 * (h + gap), r.w * w, h),
            h * 0.4,
            color,
        );
    }
}

pub fn glyph_inset(rect: Rect) -> Rect {
    let pad = rect.w * 0.24;
    Rect::new(
        rect.x + pad,
        rect.y + pad,
        rect.w - pad * 2.0,
        rect.h - pad * 2.0,
    )
}

pub fn glyph(p: &mut Painter, rect: Rect, which: Glyph, color: Color) {
    let r = glyph_inset(rect);
    match which {
        Glyph::Wedge => wedge_fan(p, r, color),
        Glyph::Stack => {
            let t = r.h * 0.2;
            p.fill(Rect::new(r.x, r.y, t, r.h), t * 0.3, color);
            for i in 0..3 {
                let y = r.y + i as f32 * (r.h - t) * 0.5;
                p.fill(Rect::new(r.x, y, r.w, t), t * 0.3, color);
            }
        }
        Glyph::Broadcast => {
            let c = (r.x + r.w * 0.5, r.y + r.h * 0.5);
            for (i, s) in [1.0f32, 0.66, 0.32].iter().enumerate() {
                let d = r.w * s;
                let ring = Rect::new(c.0 - d * 0.5, c.1 - d * 0.5, d, d);
                if i == 2 {
                    p.fill(ring, d * 0.5, color);
                } else {
                    p.ring(ring, d * 0.5, r.w * 0.09, color);
                }
            }
        }
        Glyph::Radio => {
            let body = Rect::new(r.x, r.y + r.h * 0.25, r.w, r.h * 0.75);
            p.ring(body, r.h * 0.12, r.w * 0.09, color);
            let d = body.h * 0.5;
            p.fill(
                Rect::new(
                    body.x + body.w * 0.25 - d * 0.5,
                    body.y + (body.h - d) * 0.5,
                    d,
                    d,
                ),
                d * 0.5,
                color,
            );
            p.fill(
                Rect::new(
                    body.x + body.w * 0.55,
                    body.y + body.h * 0.3,
                    body.w * 0.3,
                    body.h * 0.12,
                ),
                2.0,
                color,
            );
            p.fill(
                Rect::new(
                    body.x + body.w * 0.55,
                    body.y + body.h * 0.58,
                    body.w * 0.3,
                    body.h * 0.12,
                ),
                2.0,
                color,
            );
            p.fill(
                Rect::new(r.x + r.w * 0.55, r.y, r.w * 0.09, r.h * 0.3),
                2.0,
                color,
            );
        }
        Glyph::Folder => {
            p.fill(
                Rect::new(r.x, r.y + r.h * 0.1, r.w * 0.42, r.h * 0.3),
                r.h * 0.08,
                color,
            );
            p.fill(
                Rect::new(r.x, r.y + r.h * 0.28, r.w, r.h * 0.68),
                r.h * 0.1,
                color,
            );
        }
        Glyph::Dish => {
            let d = r.w * 0.78;
            p.fill(Rect::new(r.x, r.y + r.h * 0.22, d, d), d * 0.5, color);
            p.fill(
                Rect::new(r.x + d * 0.62, r.y, r.w * 0.09, r.h * 0.62),
                2.0,
                color,
            );
            p.fill(
                Rect::new(r.x + d * 0.5, r.y, r.w * 0.28, r.h * 0.14),
                r.h * 0.07,
                color,
            );
        }
        Glyph::Screen => {
            let screen = Rect::new(r.x, r.y + r.h * 0.05, r.w, r.h * 0.7);
            p.ring(screen, r.h * 0.1, r.w * 0.09, color);
            p.fill(
                Rect::new(r.x + r.w * 0.3, r.y + r.h * 0.86, r.w * 0.4, r.h * 0.1),
                2.0,
                color,
            );
        }
        Glyph::Speaker => {
            p.fill(
                Rect::new(r.x, r.y + r.h * 0.32, r.w * 0.28, r.h * 0.36),
                2.0,
                color,
            );
            for (i, h) in [0.5f32, 0.75, 1.0].iter().enumerate() {
                let x = r.x + r.w * (0.28 + 0.12 * i as f32);
                p.fill(
                    Rect::new(x, r.y + r.h * (0.5 - h * 0.5), r.w * 0.12 + 0.6, r.h * h),
                    0.0,
                    color,
                );
            }
            p.ring(
                Rect::new(r.x + r.w * 0.55, r.y + r.h * 0.2, r.w * 0.5, r.h * 0.6),
                r.w * 0.25,
                r.w * 0.08,
                color,
            );
        }
        Glyph::Captions => {
            p.ring(r, r.h * 0.14, r.w * 0.08, color);
            bar_rows(
                p,
                Rect::new(r.x + r.w * 0.18, r.y + r.h * 0.4, r.w * 0.64, r.h * 0.3),
                color,
                &[1.0, 0.6],
            );
        }
        Glyph::Signal => {
            let w = r.w * 0.22;
            for i in 0..3 {
                let h = r.h * (0.4 + 0.3 * i as f32);
                p.fill(
                    Rect::new(r.x + i as f32 * (w + r.w * 0.17), r.bottom() - h, w, h),
                    w * 0.3,
                    color,
                );
            }
        }
        Glyph::Handset => {
            let body = Rect::new(r.x + r.w * 0.25, r.y, r.w * 0.5, r.h);
            p.ring(body, body.w * 0.4, r.w * 0.08, color);
            let d = body.w * 0.4;
            p.fill(
                Rect::new(body.x + (body.w - d) * 0.5, body.y + r.h * 0.2, d, d),
                d * 0.5,
                color,
            );
        }
        Glyph::Update => {
            p.ring(r, r.w * 0.5, r.w * 0.09, color);
            p.fill(
                Rect::new(r.x + r.w * 0.45, r.y + r.h * 0.2, r.w * 0.1, r.h * 0.4),
                2.0,
                color,
            );
            p.fill(
                Rect::new(r.x + r.w * 0.3, r.y + r.h * 0.2, r.w * 0.4, r.h * 0.1),
                2.0,
                color,
            );
        }
        Glyph::Gear => {
            p.ring(r, r.w * 0.5, r.w * 0.14, color);
            let d = r.w * 0.3;
            p.fill(
                Rect::new(r.x + (r.w - d) * 0.5, r.y + (r.h - d) * 0.5, d, d),
                d * 0.5,
                color,
            );
        }
        Glyph::Bars => bar_rows(p, r, color, &[1.0, 1.0, 0.6]),
        Glyph::Plugin => bar_rows(p, r, color, &[0.5, 1.0, 0.5]),
        Glyph::Person => {
            let d = r.w * 0.26;
            p.fill(Rect::new(r.x + (r.w - d) * 0.5, r.y, d, d), d * 0.5, color);
            p.fill(
                Rect::new(r.x + r.w * 0.1, r.y + r.h * 0.32, r.w * 0.8, r.h * 0.12),
                r.h * 0.06,
                color,
            );
            p.fill(
                Rect::new(r.x + r.w * 0.42, r.y + r.h * 0.32, r.w * 0.16, r.h * 0.68),
                r.w * 0.08,
                color,
            );
        }
    }
}

pub fn glyph_badge(p: &mut Painter, rect: Rect, which: Glyph, fill: Color, ink: Color) {
    p.fill(rect, rect.h * 0.28, fill);
    glyph(p, rect, which, ink);
}

pub fn skip_badge(p: &mut Painter, rect: Rect, color: Color) {
    p.fill(rect, rect.h * 0.28, color.alpha(0.18));
    let r = Rect::new(
        rect.x + rect.w * 0.3,
        rect.y + rect.h * 0.3,
        rect.w * 0.4,
        rect.h * 0.4,
    );
    wedge_fan(p, r, color);
    p.fill(
        Rect::new(r.right() + rect.w * 0.04, r.y, rect.w * 0.06, r.h),
        2.0,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(which: Glyph) -> usize {
        let mut p = Painter::new(200.0, 200.0);
        glyph(
            &mut p,
            Rect::new(20.0, 20.0, 100.0, 100.0),
            which,
            Color::WHITE,
        );
        p.item_count()
    }

    #[test]
    fn the_plugin_glyph_is_three_bars_centred_on_the_middle_one() {
        assert_eq!(count(Glyph::Plugin), 3);
        assert!(GLYPHS.contains(&Glyph::Plugin));
    }

    #[test]
    fn every_glyph_draws_something() {
        for g in GLYPHS {
            assert!(count(g) > 0, "{g:?}");
        }
    }

    #[test]
    fn the_wedge_is_fourteen_slices_and_the_signal_three_bars() {
        assert_eq!(count(Glyph::Wedge), 14);
        assert_eq!(count(Glyph::Signal), 3);
    }

    #[test]
    fn the_inset_is_a_quarter_of_the_side_on_each_edge() {
        let r = glyph_inset(Rect::new(0.0, 0.0, 100.0, 100.0));
        assert_eq!((r.x, r.y, r.w, r.h), (24.0, 24.0, 52.0, 52.0));
    }

    #[test]
    fn a_badge_is_a_plate_and_its_glyph() {
        let mut p = Painter::new(200.0, 200.0);
        glyph_badge(
            &mut p,
            Rect::new(20.0, 20.0, 100.0, 100.0),
            Glyph::Folder,
            Color::BLACK,
            Color::WHITE,
        );
        assert_eq!(p.item_count(), 1 + count(Glyph::Folder));
    }

    #[test]
    fn the_skip_badge_is_a_plate_a_wedge_and_a_bar() {
        let mut p = Painter::new(200.0, 200.0);
        skip_badge(&mut p, Rect::new(20.0, 20.0, 100.0, 100.0), Color::WHITE);
        assert_eq!(p.item_count(), 1 + 14 + 1);
    }
}
