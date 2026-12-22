#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

const LENGTH_FACTOR: f32 = 1.5;
const TEXT_FACTOR: f32 = 0.5;
const ALPHA_FACTOR: f32 = 0.5;

fn scaled(base: &Theme) -> BadgeMetrics {
    let m = base.badge_metrics();
    BadgeMetrics {
        inset: m.inset * LENGTH_FACTOR,
        pad_x: m.pad_x * LENGTH_FACTOR,
        pad_y: m.pad_y * LENGTH_FACTOR,
        text: m.text * TEXT_FACTOR,
        mark: m.mark * TEXT_FACTOR,
        dot: m.dot * TEXT_FACTOR,
        gap: m.gap * LENGTH_FACTOR,
        radius: m.radius * LENGTH_FACTOR,
        fill_alpha: m.fill_alpha * ALPHA_FACTOR,
        halo: m.halo * LENGTH_FACTOR,
        halo_alpha: m.halo_alpha * ALPHA_FACTOR,
    }
}

fn styled_toml(base: &Theme) -> String {
    let s = scaled(base);
    format!(
        "[tokens.badge]\ninset = {}\npad_x = {}\npad_y = {}\ntext = {}\nmark = {}\ndot = {}\ngap = {}\nradius = {}\nfill_alpha = {}\nhalo = {}\nhalo_alpha = {}\n",
        s.inset,
        s.pad_x,
        s.pad_y,
        s.text,
        s.mark,
        s.dot,
        s.gap,
        s.radius,
        s.fill_alpha,
        s.halo,
        s.halo_alpha
    )
}

fn styled(base: Theme) -> Theme {
    Theme::from_toml(base, &styled_toml(&base)).unwrap()
}

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn render(r: &mut Renderer, p: &Painter) -> (u32, Vec<u8>) {
    r.render(p).unwrap();
    let (w, _, px) = r.read_rgba().unwrap();
    (w, px)
}

fn pixel(px: &(u32, Vec<u8>), x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * px.0 + x as u32) * 4) as usize;
    [px.1[i], px.1[i + 1], px.1[i + 2]]
}

fn close(a: [u8; 3], b: [u8; 3]) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= 3)
}

fn byte(c: Color) -> [u8; 3] {
    [
        (c.r * 255.0).round() as u8,
        (c.g * 255.0).round() as u8,
        (c.b * 255.0).round() as u8,
    ]
}

fn backdrop(p: &mut Painter, w: f32, h: f32) {
    p.fill(Rect::new(0.0, 0.0, w, h), 0.0, Color::WHITE);
}

fn label(theme: &Theme) -> Badge<'static> {
    Badge {
        text: "",
        mark: BadgeMark::None,
        ink: theme.accent,
    }
}

#[test]
fn every_corner_badge_sits_at_its_inset_with_a_rounded_corner_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let theme = styled(base);
        let skin = Skin::new(theme);
        let m = theme.badge_metrics();
        for (w, h) in SIZES {
            let area = Rect::new(20.0, 30.0, w * 0.5, h * 0.4);
            for corner in Corner::ALL {
                let mut b = label(&theme);
                b.text = "1234 watching";
                let mut p = Painter::new(w, h);
                backdrop(&mut p, w, h);
                let at = corner_badge(&mut r, &mut p, &skin, area, corner, &b);
                let px = render(&mut r, &p);
                let dx = if corner.is_left() {
                    at.x - area.x
                } else {
                    area.right() - at.right()
                };
                let dy = if corner.is_top() {
                    at.y - area.y
                } else {
                    area.bottom() - at.bottom()
                };
                assert_eq!((dx, dy), (m.inset, m.inset), "{corner:?} {w}");
                let fill = pixel(&px, at.x + 2.0, at.y + at.h * 0.5);
                assert!(!close(fill, [255, 255, 255]), "{corner:?} {w}: no fill");
                assert!(
                    close(pixel(&px, at.x + 0.5, at.y + 0.5), [255, 255, 255]),
                    "{corner:?} {w}: corner not rounded"
                );
                assert!(close(pixel(&px, at.x + m.radius, at.y + m.radius), fill));
            }
        }
    }
}

#[test]
fn the_dot_and_its_halo_paint_the_accent_at_the_mark_centre() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let theme = styled(base);
        let skin = Skin::new(theme);
        let m = theme.badge_metrics().bare();
        for (w, h) in SIZES {
            let mut b = label(&theme);
            b.mark = BadgeMark::Dot;
            b.text = "Live now";
            let at = Rect::new(40.0, 60.0, 120.0, 20.0);
            let mut p = Painter::new(w, h);
            backdrop(&mut p, w, h);
            badge(&mut r, &mut p, &skin, &m, at, &b);
            let px = render(&mut r, &p);
            let cy = at.y + at.h * 0.5;
            let centre = pixel(&px, at.x + m.dot * 0.5, cy);
            assert!(close(centre, byte(theme.accent)), "{w}: {centre:?}");
            let halo = pixel(&px, at.x - m.halo * 0.5, cy);
            assert!(!close(halo, [255, 255, 255]), "{w}: no halo");
            assert!(!close(halo, byte(theme.accent)), "{w}: halo is solid");
            let outside = pixel(&px, at.x - m.halo - 2.0, cy);
            assert!(close(outside, [255, 255, 255]), "{w}: halo too wide");
        }
    }
}

#[test]
fn a_pair_never_overlaps_and_the_start_badge_gives_way() {
    let mut r = renderer();
    let theme = styled(Theme::cinema());
    let skin = Skin::new(theme);
    let m = theme.badge_metrics();
    for w in [160.0, 228.0, 366.0, 640.0] {
        let rect = Rect::new(0.0, 0.0, w, w * 0.56);
        for top in [true, false] {
            let start = Badge {
                text: "100000 watching",
                mark: BadgeMark::Dot,
                ink: theme.accent,
            };
            let end = Badge {
                text: "1M",
                mark: BadgeMark::Icon(Icon::Signal),
                ink: theme.accent,
            };
            let (a, e) = badge_pair_layout(&mut r, &skin, &m, rect, top, Some(&start), Some(&end));
            let (a, e) = (a.unwrap(), e.unwrap());
            assert!(a.right() <= e.x + 0.01, "{w}: {a:?} {e:?}");
            assert!(a.x >= rect.x && e.right() <= rect.right());
            assert_eq!(a.y, e.y);
        }
    }
}

#[test]
fn defaults_follow_the_theme_scale_and_toml_overrides_each_key() {
    let t = Theme::cinema();
    let m = t.badge_metrics();
    assert_eq!(m.text, t.type_scale.caption);
    assert_eq!(m.inset, t.spacing.pill_gap);
    assert_eq!(m.radius, t.spacing.small_radius);
    assert_eq!(m.fill_alpha, t.card.chip_fill_alpha);
    assert!(m.halo <= m.pad_x, "the default halo stays inside the fill");
    for base in [Theme::cinema(), Theme::daylight()] {
        assert_eq!(styled(base).badge_metrics(), scaled(&base));
        let back = Theme::from_toml(base, &styled(base).to_toml()).unwrap();
        assert_eq!(back.badge_metrics(), scaled(&base));
        assert_eq!(base.badge.inset, None);
    }
    assert!(Theme::from_toml(Theme::cinema(), "[tokens.badge]\nnope = 1.0\n").is_err());
}

const CLIENT_SET: [f32; 11] = [10.0, 8.0, 2.0, 13.0, 12.0, 7.0, 6.0, 6.0, 0.8, 4.0, 0.22];

#[test]
fn no_built_in_theme_defaults_to_one_client_s_badge_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let m = t.badge_metrics();
        let got = [
            m.inset,
            m.pad_x,
            m.pad_y,
            m.text,
            m.mark,
            m.dot,
            m.gap,
            m.radius,
            m.fill_alpha,
            m.halo,
            m.halo_alpha,
        ];
        assert_ne!(got, CLIENT_SET, "{}", t.name);
        let shared = got
            .iter()
            .zip(CLIENT_SET)
            .filter(|(a, b)| **a == *b)
            .count();
        assert!(shared < CLIENT_SET.len() / 2, "{}: {shared} shared", t.name);
    }
}
