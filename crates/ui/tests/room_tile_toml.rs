#![cfg(feature = "toml")]

use std::sync::Arc;

use glass_bench_core::{Rect, Scale};
use glass_bench_paint::Quality;
use glass_bench_render::{Gpu, Painter, Renderer};
use glass_bench_ui::*;

const SIZES: [(f32, f32); 2] = [(390.0, 844.0), (1280.0, 800.0)];
const LINES: [&str; 2] = ["Lights on", "Door locked"];

fn renderer() -> Renderer {
    Renderer::new(Arc::new(Gpu::software().unwrap())).unwrap()
}

fn pixel(px: &[u8], w: u32, x: f32, y: f32) -> [u8; 3] {
    let i = ((y as u32 * w + x as u32) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

fn draw(r: &mut Renderer, theme: Theme, w: f32, h: f32) -> (RoomTileLayout, u32, Vec<u8>) {
    let skin = Skin::new(theme);
    let sc = Scale::fit(w, h, 1080.0, 1500.0);
    let area = Rect::new(0.0, 0.0, w, h);
    let place = PlanPlacement::fit(
        area,
        PlanSpace {
            width: 1000.0,
            height: 700.0,
        },
    );
    let spec = RoomTileSpec {
        name: "Kitchen",
        hero: "21.5",
        lines: &LINES,
    };
    let placed = place.place(Rect::new(20.0, 20.0, 480.0, 320.0));
    let layout = room_tile_layout(&skin, &sc, placed, &spec);
    let q = Quality::High.profile();
    let look = RoomTileLook {
        focus: 0.5,
        ..RoomTileLook::REST
    };
    let mut p = Painter::new(w, h);
    room_tile(&mut p, &skin, &q, &layout, &spec, &look);
    r.render(&p).unwrap();
    let (rw, _, px) = r.read_rgba().unwrap();
    (layout, rw, px)
}

fn derived(base: &Theme) -> String {
    let alpha = base.room_tile.name_alpha * 0.5;
    let epsilon = (base.room_tile.focus_epsilon + 0.55).min(1.0);
    format!("[tokens.room_tile]\nname_alpha = {alpha}\nfocus_epsilon = {epsilon}\n")
}

#[test]
fn a_toml_room_tile_sets_name_alpha_and_focus_epsilon_at_two_sizes() {
    let mut r = renderer();
    for base in [Theme::cinema(), Theme::daylight()] {
        let styled = Theme::from_toml(base, &derived(&base)).unwrap();
        assert_eq!(styled.room_tile.name_alpha, base.room_tile.name_alpha * 0.5);
        for (w, h) in SIZES {
            let (l, bw, ppx) = draw(&mut r, base, w, h);
            let (_, sw, spx) = draw(&mut r, styled, w, h);
            let name = (l.name.x + 2.0, l.name.y + l.name.h * 0.5);
            assert_ne!(
                pixel(&ppx, bw, name.0, name.1),
                pixel(&spx, sw, name.0, name.1)
            );
            let ring = l.focus_ring;
            let at = (ring.x + 1.0, ring.y + ring.h * 0.5);
            let base_ring = pixel(&ppx, bw, at.0, at.1);
            let styled_ring = pixel(&spx, sw, at.0, at.1);
            assert_ne!(base_ring, styled_ring);
        }
    }
}

#[test]
fn the_default_room_tile_keeps_todays_numbers() {
    for t in [Theme::cinema(), Theme::daylight()] {
        let rt = t.room_tile;
        assert_eq!((rt.name_alpha, rt.line_alpha), (0.8, 0.65));
        assert_eq!(rt.focus_epsilon, 0.02);
    }
}
