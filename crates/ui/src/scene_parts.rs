use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, TextAlign, TextureId, cover_uv};

use crate::components::backdrop_gradient;
use crate::theme::Skin;

#[derive(Clone, Copy, Debug)]
pub struct Glow {
    pub rect: Rect,
    pub color: Color,
}

pub fn glowing_backdrop(
    p: &mut Painter,
    full: Rect,
    base: Color,
    wash: Color,
    angle_deg: f32,
    glows: &[Glow],
) {
    backdrop_gradient(p, full, base, base, wash, angle_deg);
    for g in glows {
        p.radial(g.rect, 0.0, g.color, g.color.alpha(0.0));
    }
    p.snapshot_backdrop();
}

pub fn dimmed_backdrop(p: &mut Painter, s: &Skin, full: Rect, blur: f32, dim: f32) {
    p.snapshot_backdrop();
    p.blurred_backdrop(full, 0.0, blur);
    p.fill(full, 0.0, s.ink(dim));
}

pub fn fade_to_ink(p: &mut Painter, s: &Skin, rect: Rect, to: f32, angle_deg: f32) {
    p.gradient(rect, 0.0, s.ink(0.0), s.ink(to), angle_deg);
}

#[derive(Clone, Copy, Debug)]
pub struct CoverLayer {
    pub tex: TextureId,
    pub size: (u32, u32),
    pub fade: f32,
}

pub fn cover_layers(
    p: &mut Painter,
    rect: Rect,
    layers: &[CoverLayer],
    focus: (f32, f32),
    tint: Color,
    alpha: f32,
) {
    let aspect = rect.w / rect.h.max(1.0);
    for l in layers {
        let uv = cover_uv(l.size, aspect, focus);
        p.image(l.tex, rect, 0.0, uv, tint.alpha(alpha * l.fade));
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThemedText {
    pub size: f32,
    pub weight: u16,
    pub alpha: f32,
    pub width: f32,
    pub lines: usize,
    pub align: TextAlign,
}

pub fn themed_text(p: &mut Painter, s: &Skin, at: (f32, f32), text: &str, t: ThemedText) {
    p.text(
        at.0,
        at.1,
        text,
        s.theme
            .type_scale
            .style(t.size, t.weight, s.txt(t.alpha))
            .width(t.width)
            .lines(t.lines)
            .align(t.align),
    );
}

#[derive(Clone, Copy, Debug)]
pub struct ColoredText {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
    pub width: Option<f32>,
    pub lines: usize,
    pub align: TextAlign,
    pub leading: Option<f32>,
}

impl ColoredText {
    pub fn new(size: f32, weight: u16, color: Color) -> ColoredText {
        ColoredText {
            size,
            weight,
            color,
            width: None,
            lines: 0,
            align: TextAlign::Left,
            leading: None,
        }
    }
}

pub fn colored_text(p: &mut Painter, at: (f32, f32), text: &str, t: ColoredText) {
    let mut style = crate::theme::read_default_theme(|theme| theme.type_scale)
        .style(t.size, t.weight, t.color)
        .align(t.align);
    if let Some(w) = t.width {
        style = style.width(w);
    }
    if t.lines > 0 {
        style = style.lines(t.lines);
    }
    if let Some(k) = t.leading {
        style = style.leading(k);
    }
    p.text(at.0, at.1, text, style);
}

pub fn cover_image(
    p: &mut Painter,
    layer: CoverLayer,
    rect: Rect,
    radius: f32,
    focus: (f32, f32),
    tint: Color,
    alpha: f32,
) {
    let uv = cover_uv(layer.size, rect.w / rect.h.max(1.0), focus);
    p.image(layer.tex, rect, radius, uv, tint.alpha(alpha * layer.fade));
}

#[derive(Clone, Copy, Debug)]
pub struct BubbleThumb {
    pub tex: TextureId,
    pub size: (f32, f32),
    pub uv: Rect,
    pub tint: Color,
}

pub fn bubble_thumb(p: &mut Painter, bubble: Rect, t: BubbleThumb) {
    let rect = Rect::new(
        bubble.x + (bubble.w - t.size.0) * 0.5,
        bubble.y + 8.0,
        t.size.0,
        t.size.1,
    );
    p.image(t.tex, rect, 12.0, t.uv, t.tint);
}

#[cfg(test)]
mod tests {
    use glass_bench_core::prelude::*;

    use super::*;
    use crate::theme::Theme;

    fn rect() -> Rect {
        Rect::new(0.0, 0.0, 100.0, 50.0)
    }

    fn skin() -> Skin {
        Skin::new(Theme::cinema())
    }

    #[test]
    fn a_glowing_backdrop_draws_the_gradient_and_one_radial_per_glow() {
        let mut bare = Painter::new(100.0, 50.0);
        glowing_backdrop(&mut bare, rect(), Color::BLACK, Color::WHITE, 160.0, &[]);
        let mut lit = Painter::new(100.0, 50.0);
        let g = Glow {
            rect: rect(),
            color: Color::WHITE,
        };
        glowing_backdrop(&mut lit, rect(), Color::BLACK, Color::WHITE, 160.0, &[g, g]);
        assert_eq!(lit.item_count(), bare.item_count() + 2);
    }

    #[test]
    fn a_dimmed_backdrop_blurs_and_tints() {
        let mut p = Painter::new(100.0, 50.0);
        dimmed_backdrop(&mut p, &skin(), rect(), 0.5, 0.4);
        assert_eq!(p.item_count(), 3);
    }

    #[test]
    fn a_fade_is_one_gradient() {
        let mut p = Painter::new(100.0, 50.0);
        fade_to_ink(&mut p, &skin(), rect(), 0.85, 180.0);
        assert_eq!(p.item_count(), 1);
    }

    #[test]
    fn cover_layers_draw_one_image_each_and_none_when_empty() {
        let layer = CoverLayer {
            tex: TextureId::WHITE,
            size: (200, 100),
            fade: 0.5,
        };
        let mut p = Painter::new(100.0, 50.0);
        cover_layers(
            &mut p,
            rect(),
            &[layer, layer],
            (0.5, 0.5),
            Color::WHITE,
            1.0,
        );
        assert_eq!(p.image_draws().len(), 2);
        let mut none = Painter::new(100.0, 50.0);
        cover_layers(&mut none, rect(), &[], (0.5, 0.5), Color::WHITE, 1.0);
        assert_eq!(none.item_count(), 0);
    }

    #[test]
    fn cover_layers_crop_a_wide_texture_to_the_target_aspect() {
        let layer = CoverLayer {
            tex: TextureId::WHITE,
            size: (400, 100),
            fade: 1.0,
        };
        let mut p = Painter::new(100.0, 50.0);
        cover_layers(&mut p, rect(), &[layer], (0.5, 0.5), Color::WHITE, 1.0);
        let uv = p.image_draws()[0].2;
        assert!(uv.w < 1.0 && uv.h > 0.99);
    }

    #[test]
    fn themed_text_uses_the_skin_text_colour_and_the_given_box() {
        let mut p = Painter::new(100.0, 50.0);
        themed_text(
            &mut p,
            &skin(),
            (0.0, 0.0),
            "hi",
            ThemedText {
                size: 20.0,
                weight: 500,
                alpha: 0.7,
                width: 80.0,
                lines: 1,
                align: TextAlign::Right,
            },
        );
        assert_eq!(p.text_runs(), vec!["hi".to_string()]);
    }
}
