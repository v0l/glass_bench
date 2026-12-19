use std::sync::Arc;

use glass_bench_render::{Color, Gpu, Painter, Rect, Renderer, TextStyle};

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn pixel(r: &mut Renderer, p: &Painter, x: u32, y: u32) -> [u8; 4] {
    r.render(p).unwrap();
    let (w, _, rgba) = r.read_rgba().unwrap();
    let i = ((y * w + x) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
}

fn label() -> TextStyle {
    TextStyle::new(24.0, 700, Color::WHITE)
}

#[test]
fn titles_under_a_row_of_cards_share_one_text_draw() {
    let mut r = renderer();
    let mut p = Painter::new(1280.0, 720.0);
    for i in 0..8 {
        let x = 20.0 + i as f32 * 150.0;
        p.fill(
            Rect::new(x, 100.0, 130.0, 180.0),
            12.0,
            Color::hex(0x334455),
        );
        p.text(x, 300.0, "Title", label());
    }
    r.render(&p).unwrap();
    assert_eq!(r.stats.texts, 8);
    assert_eq!(r.stats.draws, 2, "one quad draw and one text draw");
}

#[test]
fn a_quad_painted_over_a_text_still_covers_it() {
    let mut r = renderer();
    let cover = Color::hex(0x204060);
    let mut p = Painter::new(320.0, 180.0);
    p.fill(Rect::new(0.0, 0.0, 320.0, 180.0), 0.0, Color::BLACK);
    p.text(
        20.0,
        40.0,
        "MMMMMMMM",
        TextStyle::new(60.0, 700, Color::WHITE),
    );
    p.fill(Rect::new(0.0, 0.0, 320.0, 180.0), 0.0, cover);
    p.text(20.0, 140.0, "x", label());
    let mut seen_white = false;
    for x in (24..300).step_by(4) {
        let px = pixel(&mut r, &p, x, 70);
        seen_white |= px[0] > 200;
    }
    assert!(!seen_white, "the covered text shows through");
    assert_eq!(r.stats.hidden_quads, 1);
    assert_eq!(r.stats.draws, 3);
}

#[test]
fn a_text_painted_over_a_later_neighbour_keeps_its_place_above_its_own_card() {
    let mut r = renderer();
    let mut p = Painter::new(320.0, 180.0);
    p.fill(Rect::new(0.0, 0.0, 150.0, 180.0), 0.0, Color::hex(0x101010));
    p.text(10.0, 40.0, "MMM", TextStyle::new(36.0, 700, Color::WHITE));
    p.fill(
        Rect::new(170.0, 0.0, 150.0, 180.0),
        0.0,
        Color::hex(0x101010),
    );
    p.text(180.0, 40.0, "MMM", TextStyle::new(36.0, 700, Color::WHITE));
    let mut white = [false; 2];
    for (side, start) in [(0usize, 12u32), (1, 182)] {
        for x in (start..start + 90).step_by(2) {
            white[side] |= pixel(&mut r, &p, x, 58)[0] > 200;
        }
    }
    assert_eq!(white, [true, true]);
    assert_eq!(r.stats.draws, 2);
}
