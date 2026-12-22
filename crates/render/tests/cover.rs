use glass_bench_render::{Color, Painter, Rect, TextureId, contain_rect, cover_uv};

const TEXTURES: [(u32, u32); 6] = [
    (240, 360),
    (384, 216),
    (300, 300),
    (512, 288),
    (1000, 1500),
    (3840, 2160),
];
const RECTS: [(f32, f32); 6] = [
    (400.0, 225.0),
    (240.0, 360.0),
    (300.0, 300.0),
    (320.0, 180.0),
    (1920.0, 1080.0),
    (90.0, 400.0),
];

#[test]
fn cover_never_stretches_and_stays_inside_the_texture() {
    for tex in TEXTURES {
        for (w, h) in RECTS {
            let uv = cover_uv(tex, w / h, (0.5, 0.5));
            let name = format!("{tex:?} into {w}x{h}");
            assert!(uv.x >= -1e-5 && uv.y >= -1e-5, "{name}");
            assert!(
                uv.right() <= 1.0 + 1e-5 && uv.bottom() <= 1.0 + 1e-5,
                "{name}"
            );
            let shown = (uv.w * tex.0 as f32) / (uv.h * tex.1 as f32);
            assert!(
                (shown / (w / h) - 1.0).abs() < 1e-4,
                "{name}: shown aspect {shown}"
            );
            assert!((uv.x + uv.w * 0.5 - 0.5).abs() < 1e-5, "{name} centred x");
            assert!((uv.y + uv.h * 0.5 - 0.5).abs() < 1e-5, "{name} centred y");
            assert!(
                uv.w >= 1.0 - 1e-5 || uv.h >= 1.0 - 1e-5,
                "{name}: shorter side fills"
            );
        }
    }
}

#[test]
fn contain_keeps_the_whole_texture_and_centres_it_inside_the_area() {
    for tex in TEXTURES {
        for (w, h) in RECTS {
            let area = Rect::new(10.0, 20.0, w, h);
            let r = contain_rect(tex, area);
            let name = format!("{tex:?} in {w}x{h}");
            assert!(
                r.x >= area.x - 1e-4 && r.right() <= area.right() + 1e-4,
                "{name}: {r:?}"
            );
            assert!(
                r.y >= area.y - 1e-4 && r.bottom() <= area.bottom() + 1e-4,
                "{name}: {r:?}"
            );
            let aspect = (r.w / r.h.max(1e-5)) / (tex.0 as f32 / tex.1 as f32);
            assert!((aspect - 1.0).abs() < 1e-3, "{name}: aspect {aspect}");
            let touches_w = (r.w - w).abs() < 1e-3;
            let touches_h = (r.h - h).abs() < 1e-3;
            assert!(touches_w || touches_h, "{name}: {r:?} fits neither side");
            let cx = r.x + r.w * 0.5;
            let cy = r.y + r.h * 0.5;
            assert!((cx - area.x - w * 0.5).abs() < 1e-3, "{name}: centred x");
            assert!((cy - area.y - h * 0.5).abs() < 1e-3, "{name}: centred y");
        }
    }
}

#[test]
fn image_contain_shows_the_whole_texture_and_records_its_radius() {
    let mut p = Painter::new(1920.0, 1080.0);
    let area = Rect::new(50.0, 60.0, 120.0, 40.0);
    p.image_contain(TextureId::WHITE, (24, 48), area, 0.0, Color::WHITE);
    p.image_cover(
        TextureId::WHITE,
        (24, 48),
        area,
        20.0,
        (0.5, 0.5),
        Color::WHITE,
    );
    let ops = p.image_ops();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].uv, Rect::new(0.0, 0.0, 1.0, 1.0));
    assert_eq!(ops[0].radius, 0.0);
    assert_eq!(ops[0].rect, Rect::new(100.0, 60.0, 20.0, 40.0));
    assert_eq!(ops[1].radius, 20.0);
}

#[test]
fn a_texture_with_the_destination_aspect_shows_whole() {
    let uv = cover_uv((384, 216), 16.0 / 9.0, (0.5, 0.5));
    assert!((uv.x).abs() < 1e-5 && (uv.y).abs() < 1e-5);
    assert!((uv.w - 1.0).abs() < 1e-5 && (uv.h - 1.0).abs() < 1e-5);
    let uv = cover_uv((240, 360), 2.0 / 3.0, (0.2, 0.9));
    assert!((uv.w - 1.0).abs() < 1e-5 && (uv.h - 1.0).abs() < 1e-5);
}

#[test]
fn portrait_into_landscape_crops_height_and_focus_moves_the_window() {
    let top = cover_uv((240, 360), 16.0 / 9.0, (0.5, 0.0));
    let mid = cover_uv((240, 360), 16.0 / 9.0, (0.5, 0.5));
    let low = cover_uv((240, 360), 16.0 / 9.0, (0.5, 1.0));
    assert_eq!(top.y, 0.0);
    assert!((low.bottom() - 1.0).abs() < 1e-5);
    assert!(mid.y > top.y && mid.y < low.y);
    assert!((mid.h - (2.0 / 3.0) / (16.0 / 9.0)).abs() < 1e-5);
}

#[test]
fn image_cover_records_the_cropped_uv() {
    let mut p = Painter::new(1920.0, 1080.0);
    let rect = Rect::new(10.0, 10.0, 400.0, 225.0);
    p.image_cover(
        TextureId::WHITE,
        (240, 360),
        rect,
        12.0,
        (0.5, 0.5),
        Color::WHITE,
    );
    let d = p.image_draws();
    assert_eq!(d.len(), 1);
    let (_, r, uv) = d[0];
    assert_eq!(r, rect);
    let shown = (uv.w * 240.0) / (uv.h * 360.0);
    assert!((shown - 400.0 / 225.0).abs() < 1e-3);
}
