use glass_bench_core::Rect;
use glass_bench_render::Painter;
use glass_bench_ui::{QUIET_MODULES, QrModules, paint_qr, qr_size};

fn decode(qr: &QrModules, scale: usize) -> Vec<String> {
    let (w, h, px) = qr.luma(scale);
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| px[y * w + x]);
    img.detect_grids()
        .into_iter()
        .map(|g| g.decode().expect("decodes").1)
        .collect()
}

#[test]
fn modules_decode_back_to_the_exact_text() {
    for text in [
        "bitcoin:bc1qyvvskf9ym8hdtt7944rkwjy6czw92fcyq8qlg3",
        "https://github.com/v0l/tvbench",
        "a",
    ] {
        let qr = QrModules::new(text).expect("fits");
        assert_eq!(decode(&qr, 6), vec![text.to_string()], "{text}");
    }
}

#[test]
fn text_too_long_for_a_code_is_refused() {
    assert!(QrModules::new(&"x".repeat(4000)).is_none());
}

#[test]
fn painted_code_uses_whole_cells_inside_its_square_with_a_quiet_zone() {
    let qr = QrModules::new("https://github.com/v0l/tvbench").unwrap();
    for side in [120.0, 233.0, 390.0, 700.0, 1400.0] {
        let mut p = Painter::new(2000.0, 2000.0);
        let r = paint_qr(&mut p, &qr, (10.0, 20.0), side);
        assert!(r.w <= side && r.w == r.h, "{side}");
        assert_eq!(r.w, qr_size(&qr, side));
        let cell = qr.fit(side);
        assert_eq!(cell.fract(), 0.0);
        assert_eq!(r.w, cell * (qr.width() + QUIET_MODULES * 2) as f32);
        let bounds = Rect::new(r.x, r.y, r.w, r.h);
        for (x, y, n) in qr.runs() {
            let ox = r.x + cell * (QUIET_MODULES + x) as f32;
            let oy = r.y + cell * (QUIET_MODULES + y) as f32;
            assert!(ox + n as f32 * cell <= bounds.right() - cell * QUIET_MODULES as f32);
            assert!(oy + cell <= bounds.bottom() - cell * QUIET_MODULES as f32);
        }
    }
}
