use std::sync::Arc;

use glass_bench_render::{Color, Gpu, Painter, Rect, Renderer, hole_scissor};

const W: u32 = 200;
const H: u32 = 120;

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn ui(holes: &[(u32, Rect)]) -> Painter {
    let mut p = Painter::new(W as f32, H as f32);
    let mut xs = vec![0.0, W as f32];
    let mut ys = vec![0.0, H as f32];
    for (_, r) in holes {
        xs.extend([r.x, r.right()]);
        ys.extend([r.y, r.bottom()]);
    }
    for v in &mut xs {
        *v = v.clamp(0.0, W as f32);
    }
    for v in &mut ys {
        *v = v.clamp(0.0, H as f32);
    }
    xs.sort_by(f32::total_cmp);
    ys.sort_by(f32::total_cmp);
    for ys2 in ys.windows(2) {
        for xs2 in xs.windows(2) {
            let cell = Rect::new(xs2[0], ys2[0], xs2[1] - xs2[0], ys2[1] - ys2[0]);
            let (cx, cy) = (cell.x + cell.w / 2.0, cell.y + cell.h / 2.0);
            let in_hole = holes
                .iter()
                .any(|(_, r)| cx >= r.x && cx < r.right() && cy >= r.y && cy < r.bottom());
            if !in_hole && cell.w > 0.0 && cell.h > 0.0 {
                p.fill(cell, 0.0, Color::new(0.2, 0.4, 0.6, 1.0));
            }
        }
    }
    p.fill(
        Rect::new(20.0, 20.0, 60.0, 30.0),
        0.0,
        Color::new(1.0, 0.0, 0.0, 0.5),
    );
    p.fill(
        Rect::new(110.0, 20.0, 20.0, 20.0),
        0.0,
        Color::new(1.0, 1.0, 0.0, 1.0),
    );
    p
}

fn shot(r: &mut Renderer, holes: &[(u32, Rect)]) -> Vec<u8> {
    shot_cut(r, holes, holes)
}

fn shot_cut(r: &mut Renderer, cut: &[(u32, Rect)], holes: &[(u32, Rect)]) -> Vec<u8> {
    r.set_holes(holes);
    r.render(&ui(cut)).unwrap();
    let (w, h, px) = r.read_rgba().unwrap();
    assert_eq!((w, h), (W, H));
    px
}

fn at(px: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * W + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

#[test]
fn an_empty_hole_list_renders_the_same_pixels_as_no_holes() {
    let mut r = renderer();
    let plain = shot(&mut r, &[]);
    shot(&mut r, &[(1, Rect::new(0.0, 0.0, 10.0, 10.0))]);
    let again = shot(&mut r, &[]);
    assert_eq!(plain, again);
}

#[test]
fn holes_are_transparent_inside_and_leave_the_rest_untouched() {
    let mut r = renderer();
    let a = Rect::new(100.0, 10.0, 40.0, 40.0);
    let b = Rect::new(150.0, 70.0, 30.0, 30.0);
    let plain = shot_cut(&mut r, &[(1, a), (2, b)], &[]);
    let holed = shot(&mut r, &[(1, a), (2, b)]);
    for y in 0..H {
        for x in 0..W {
            let (xf, yf) = (x as f32 + 0.5, y as f32 + 0.5);
            let inside = |r: Rect| xf >= r.x && xf < r.right() && yf >= r.y && yf < r.bottom();
            let badge = Rect::new(110.0, 20.0, 20.0, 20.0);
            if inside(a) && inside(badge) && xf < badge.right() && yf < badge.bottom() {
                let (g, p) = (at(&holed, x, y), at(&plain, x, y));
                assert_eq!(g[3], 255, "{x},{y}");
                for c in 0..3 {
                    assert!(g[c].abs_diff(p[c]) <= 2, "{x},{y} {g:?} {p:?}");
                }
            } else if inside(a) || inside(b) {
                assert_eq!(at(&holed, x, y), [0, 0, 0, 0], "{x},{y}");
            } else {
                assert_eq!(at(&holed, x, y), at(&plain, x, y), "{x},{y}");
            }
        }
    }
}

#[test]
fn the_ui_drawn_over_a_hole_stays_intact() {
    let mut r = renderer();
    let hole = Rect::new(10.0, 10.0, 90.0, 60.0);
    let holed = shot(&mut r, &[(1, hole)]);
    let over = at(&holed, 40, 30);
    assert_eq!(over[3], 128);
    assert!(over[0] > 100 && over[1] == 0 && over[2] == 0, "{over:?}");
    assert_eq!(at(&holed, 15, 15), [0, 0, 0, 0]);
}

#[test]
fn a_hole_partly_off_screen_is_clipped_to_the_surface() {
    let mut r = renderer();
    let holed = shot(&mut r, &[(1, Rect::new(-30.0, -30.0, 50.0, 50.0))]);
    assert_eq!(at(&holed, 0, 0), [0, 0, 0, 0]);
    assert_eq!(at(&holed, 19, 19), [0, 0, 0, 0]);
    assert_ne!(at(&holed, 25, 25)[3], 0);
    let off = Rect::new(W as f32 + 5.0, 0.0, 20.0, 20.0);
    let holed = shot(&mut r, &[(1, off)]);
    let plain = shot_cut(&mut r, &[(1, off)], &[]);
    assert_eq!(holed, plain);
}

#[test]
fn the_scissor_clips_each_rect_to_the_surface() {
    assert_eq!(
        hole_scissor(Rect::new(-10.0, -10.0, 30.0, 30.0), 100.0, 100.0),
        Some((0, 0, 20, 20))
    );
    assert_eq!(
        hole_scissor(Rect::new(90.0, 90.0, 30.0, 30.0), 100.0, 100.0),
        Some((90, 90, 10, 10))
    );
    assert_eq!(
        hole_scissor(Rect::new(120.0, 0.0, 10.0, 10.0), 100.0, 100.0),
        None
    );
    assert_eq!(
        hole_scissor(Rect::new(10.0, 10.0, 0.5, 5.0), 100.0, 100.0),
        None
    );
}
