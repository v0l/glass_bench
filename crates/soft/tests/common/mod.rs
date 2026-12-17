use std::sync::Arc;

use glass_bench_core::focus::Key;
use glass_bench_core::text_field::TextField;
use glass_bench_core::{Color, Rect};
use glass_bench_paint::{Painter, Quality, TextMeasurer};
use glass_bench_render::{Gpu, Renderer};
use glass_bench_soft::{Fonts, Soft};
use glass_bench_ui::*;

pub const W: usize = 640;
pub const H: usize = 360;

pub fn fonts() -> Fonts {
    let mut f = Fonts::new();
    for (w, data) in [
        (400, glass_bench_fonts::INTER[0]),
        (500, glass_bench_fonts::INTER[1]),
        (700, glass_bench_fonts::INTER[2]),
    ] {
        assert!(f.add(w, data));
    }
    f
}

pub fn wgpu_renderer(msaa: Option<u32>) -> Renderer {
    let mut r = Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap();
    r.quality = Quality::Low;
    r.msaa_override = msaa;
    r
}

pub fn wgpu_pixels(r: &mut Renderer, p: &Painter) -> Vec<u8> {
    r.render(p).unwrap();
    let (_, _, px) = r.read_rgba().unwrap();
    px
}

pub fn soft_pixels(s: &mut Soft, p: &Painter) -> Vec<u8> {
    s.render(p);
    s.rgba().to_vec()
}

pub fn shapes_scene() -> Painter {
    let mut p = Painter::new(W as f32, H as f32);
    p.fill(
        Rect::new(0.0, 0.0, W as f32, H as f32),
        0.0,
        Color::hex(0x101820),
    );
    p.gradient(
        Rect::new(20.5, 20.25, 200.0, 90.0),
        18.0,
        Color::hex(0x2a5bd7),
        Color::hex(0xd72a8a),
        35.0,
    );
    p.fill(
        Rect::new(240.3, 20.7, 120.0, 90.0),
        45.0,
        Color::hex(0x20c997).alpha(0.8),
    );
    p.ring(
        Rect::new(380.0, 22.0, 120.0, 80.0),
        16.0,
        4.0,
        Color::hex(0xffd43b),
    );
    p.radial(
        Rect::new(520.0, 20.0, 100.0, 100.0),
        50.0,
        Color::hex(0xffffff),
        Color::hex(0x364fc7),
    );
    p.push_clip(Rect::new(30.0, 140.0, 150.0, 70.0));
    p.fill(
        Rect::new(10.0, 130.0, 300.0, 100.0),
        24.0,
        Color::hex(0xf76707),
    );
    p.pop_clip();
    p.push_alpha(0.5);
    p.fill(
        Rect::new(200.0, 150.0, 200.0, 120.0),
        10.0,
        Color::hex(0xffffff),
    );
    p.pop_alpha();
    p.push_scale_about(500.0, 250.0, 0.8);
    p.fill(
        Rect::new(430.0, 200.0, 140.0, 100.0),
        20.0,
        Color::hex(0x862e9c),
    );
    p.pop_transform();
    p.line((20.0, 300.0), (200.0, 330.0), 4.0, Color::hex(0xff6b6b));
    p.line(
        (220.0, 340.5),
        (220.0, 280.25),
        3.0,
        Color::hex(0x74c0fc).alpha(0.8),
    );
    p.line((260.3, 290.0), (261.0, 291.0), 6.0, Color::hex(0xfab005));
    p.push_clip(Rect::new(300.0, 280.0, 60.0, 40.0));
    p.line((280.0, 270.0), (380.0, 330.0), 5.0, Color::hex(0x69db7c));
    p.pop_clip();
    p.line((400.0, 300.0), (560.0, 280.0), 2.5, Color::hex(0xffffff));
    p
}

pub fn widgets_scene<M: TextMeasurer>(m: &mut M) -> Painter {
    let skin = Skin::new(Theme::cinema());
    let th = skin.theme;
    let mut p = Painter::new(W as f32, H as f32);
    p.fill(
        Rect::new(0.0, 0.0, W as f32, H as f32),
        0.0,
        Color::hex(0x161a22),
    );
    button(
        m, &mut p, &skin, "Start", 24.0, 24.0, 0.0, None, true, th.accent,
    );
    button(
        m, &mut p, &skin, "Cancel", 160.0, 24.0, 1.0, None, false, th.accent,
    );
    let layout = text_input_layout(&th, Rect::new(24.0, 100.0, 300.0, 48.0));
    let field = TextField::new(40).with_text("hello world");
    let mut st = TextInputState::new(&th);
    st.fit(
        m,
        &th.text_input,
        &layout,
        &field.display(),
        th.type_scale.medium,
    );
    text_input(&mut p, &skin, m, &layout, &field, &st, 1.0, "Name");
    let segs = [
        Segment::new("Day"),
        Segment::new("Week"),
        Segment::new("Month"),
    ];
    let cfg = SegmentedConfig::default();
    let meas = measure_segments(m, &skin, &segs, &cfg);
    let sl = layout_segments(
        &th.segmented,
        &meas,
        Rect::new(24.0, 170.0, 360.0, 44.0),
        &cfg,
    );
    let ss = SegmentedState::new(&th, 3, 1);
    segmented_control(&mut p, &skin, &segs, &sl, &ss);
    let slay = slider_layout(&th.slider, Rect::new(24.0, 240.0, 360.0, 40.0));
    let slst = SliderState::new(&th, SliderSpec::new(0.0, 100.0, 1.0), 40.0);
    slider(&mut p, &skin, &slay, &slst, 1.0, "Level");
    let views = [ToastView {
        id: 1,
        text: "Saved".to_string(),
        action: Some("Undo".to_string()),
        slot: 0.0,
        alpha: 1.0,
        leaving: false,
    }];
    let measures = measure_toasts(m, &skin, &views);
    let tl = layout_toasts(
        &th,
        &ToastConfig::default(),
        &views,
        &measures,
        Rect::new(0.0, 0.0, W as f32, H as f32),
    );
    toast_stack(&mut p, &skin, &views, &tl);
    let _ = Key::Down;
    p
}

pub fn mean_abs(a: &[u8], b: &[u8]) -> f64 {
    let mut s = 0u64;
    let mut n = 0u64;
    for (pa, pb) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        for k in 0..3 {
            s += (pa[k] as i32 - pb[k] as i32).unsigned_abs() as u64;
            n += 1;
        }
    }
    s as f64 / n as f64
}

pub fn max_abs(a: &[u8], b: &[u8]) -> u32 {
    let mut m = 0;
    for (pa, pb) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        for k in 0..3 {
            m = m.max((pa[k] as i32 - pb[k] as i32).unsigned_abs());
        }
    }
    m
}
