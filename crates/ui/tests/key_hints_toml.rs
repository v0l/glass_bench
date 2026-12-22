#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::Rect;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];

struct Fake;

impl TextMeasure for Fake {
    fn width(&mut self, text: &str, _size: f32, _weight: u16) -> f32 {
        text.chars().count() as f32 * 12.0
    }
}

fn hints() -> [Hint<'static>; 2] {
    [
        Hint {
            key: "Esc",
            label: "back",
        },
        Hint {
            key: "Tab",
            label: "next",
        },
    ]
}

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (HintBarLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let list = hints();
    let layout = hint_bar_layout(&mut Fake, &skin, &list, Rect::new(0.0, 0.0, w, h), 40.0);
    let mut p = Painter::new(w, h);
    hint_bar(&mut p, &skin, &list, &layout, 1.0);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (layout, rw, px)
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

fn derived(base: &Theme) -> String {
    let k = &base.key_hints;
    format!(
        "[tokens.key_hints]\ncap_h = {}\nbar_h = {}\ncap_gap = {}\ncap_radius = 0.0\ncap_alpha = 1.0\n",
        k.cap_h * 1.5,
        k.bar_h * 1.5,
        k.cap_gap * 2.0,
    )
}

#[test]
fn a_toml_key_hint_bar_sets_height_gap_and_cap_look_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        for (w, h) in SIZES {
            let (plain, ..) = draw(&mut r, base, w, h);
            let (l, pw, px) = draw(&mut r, styled, w, h);
            assert_eq!(l.bar.h, base.key_hints.bar_h * 1.5);
            assert_eq!(l.cells[0].key.h, base.key_hints.cap_h * 1.5);
            assert_eq!(
                l.cells[0].label_x - l.cells[0].key.right(),
                base.key_hints.cap_gap * 2.0
            );
            assert!(l.bar.w > plain.bar.w);
            let key = l.cells[0].key;
            let corner = pixel(&px, pw, key.x + 0.5, key.y + 0.5);
            let centre = pixel(&px, pw, key.x + key.w * 0.5, key.bottom() - 2.0);
            let paper = styled.paper;
            let want = [
                (paper.r * 255.0).round() as u8,
                (paper.g * 255.0).round() as u8,
                (paper.b * 255.0).round() as u8,
            ];
            for i in 0..3 {
                assert!(corner[i].abs_diff(want[i]) <= 3, "{corner:?} {want:?}");
                assert!(centre[i].abs_diff(want[i]) <= 3, "{centre:?} {want:?}");
            }
        }
    }
}

#[test]
fn the_default_key_hint_bar_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let k = t.key_hints;
        assert_eq!((k.cap_size, k.label_size, k.cap_pad), (24.0, 26.0, 28.0));
        assert_eq!((k.cap_gap, k.cell_gap, k.cap_h), (12.0, 36.0, 42.0));
        assert_eq!((k.bar_h, k.bar_pad, k.room_margin), (68.0, 24.0, 80.0));
        assert_eq!(
            (k.cap_radius, k.cap_alpha, k.label_alpha),
            (12.0, 0.92, 0.9)
        );
    }
}
