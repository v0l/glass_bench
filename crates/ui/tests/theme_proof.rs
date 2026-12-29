use std::sync::Arc;

use glass_bench_core::{Color, Rect};
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

fn proof(base: Theme) -> Theme {
    let mut t = base;
    t.paper = Color::hex(0xf4efe6);
    t.ink = Color::hex(0x22303c);
    t.accent = Color::hex(0xc2410c);
    let mut t = t
        .with_frame_override(
            Framed::Card,
            FrameStyleOverride {
                radius: Some(0.0),
                border: Some(5.0),
                ..FrameStyleOverride::NONE
            },
        )
        .with_frame_override(
            Framed::TextInput,
            FrameStyleOverride {
                radius: Some(4.0),
                min_height: Some(90.0),
                pad: Some(Insets::all(30.0)),
                ..FrameStyleOverride::NONE
            },
        )
        .with_frame_override(
            Framed::Panel,
            FrameStyleOverride {
                pad: Some(Insets::all(33.0)),
                ..FrameStyleOverride::NONE
            },
        );
    t.type_scale.display = 91.0;
    t.type_scale.title = 47.0;
    t.type_scale.hint = 21.0;
    t.type_scale.caption = 15.0;
    t.icons.stroke = 7.0;
    t
}

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn icon_lit(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> usize {
    let mut p = Painter::new(w, h);
    p.fill(
        Rect::new(0.0, 0.0, w, h),
        0.0,
        Color::new(0.0, 0.0, 0.0, 1.0),
    );
    icon_with(
        &mut p,
        Rect::new((w - 160.0) * 0.5, (h - 160.0) * 0.5, 160.0, 160.0),
        Icon::Info,
        "",
        700,
        Color::WHITE,
        &theme.icons,
    );
    r.render(&p).unwrap();
    let (_, _, px) = r.read_rgba().unwrap();
    px.as_chunks::<4>().0.iter().filter(|c| c[0] > 128).count()
}

fn corner_pixel(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> [u8; 3] {
    let skin = Skin::new(theme);
    let mut p = Painter::new(w, h);
    p.fill(
        Rect::new(0.0, 0.0, w, h),
        0.0,
        Color::new(0.0, 1.0, 0.0, 1.0),
    );
    let rect = Rect::new(10.0, 10.0, w - 20.0, h - 20.0);
    let art = CardArt {
        title: "",
        from: Color::new(1.0, 0.0, 0.0, 1.0),
        to: Color::new(1.0, 0.0, 0.0, 1.0),
        image: None,
        progress: None,
        tag: None,
        tag_fill: None,
        note: None,
    };
    let look = CardLook::new(&skin, 0.0);
    card(r, &mut p, &skin, rect, &art, &look, 0.0, &mut |_, _| {});
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    let i = ((11 * rw + 11) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

#[test]
fn a_theme_restyles_card_input_panel_and_type_scale() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let t = proof(base);
        assert_eq!(t.radii.card, 0.0);
        assert_eq!(t.frames.card.border, Some(5.0));
        assert_eq!(t.text_input.radius, 4.0);
        assert_eq!(t.text_input.min_height, 90.0);
        assert_eq!(t.text_input.pad, 30.0);
        assert_eq!(t.type_scale.display, 91.0);
        assert_eq!(t.type_scale.title, 47.0);
        assert_eq!(t.type_scale.hint, 21.0);
        assert_eq!(t.type_scale.caption, 15.0);
        assert_eq!(t.icons.stroke, 7.0);
        for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
            let square = corner_pixel(&mut r, t, w, h);
            let round = corner_pixel(&mut r, base, w, h);
            assert!(square[0] > 150 && square[1] < 60, "{square:?}");
            assert!(round[1] > square[1], "{round:?} vs {square:?}");
            let area = Rect::new(0.0, 0.0, w - 20.0, 48.0);
            assert_eq!(text_input_layout(&t, area).bounds.h, 90.0);
            assert_eq!(text_input_layout(&t, area).text.x, 30.0);
            let thick = icon_lit(&mut r, t, w, h);
            let thin = icon_lit(&mut r, base, w, h);
            assert!(thick > thin, "{w}x{h}: icon stroke {thick} <= {thin}");
        }
    }
}

#[test]
fn a_themed_panel_pad_moves_the_panel_inner_rect_at_two_sizes() {
    for base in [Theme::cinema(), Theme::daylight()] {
        let t = proof(base);
        for (w, h) in [(390.0, 844.0), (1280.0, 800.0)] {
            let area = Rect::new(0.0, 0.0, w, h);
            let width = (w * 0.7).max(300.0);
            let styled = panel_frame_with(&t.panel, area, width, 300.0, 0.0);
            let plain = panel_frame_with(&base.panel, area, width, 300.0, 0.0);
            let want = (styled.outer.w * t.panel.pad_share).clamp(33.0, 53.0);
            assert_eq!(styled.pad, want);
            assert!(styled.pad > plain.pad);
            assert_eq!(styled.inner.x, styled.outer.x + styled.pad);
            assert!(styled.inner.x > plain.inner.x);
            assert!(styled.inner.w < plain.inner.w);
        }
    }
}
