use glass_bench_core::flow::{Align, Dim, Edges, FlexStyle, Item, Justify, flex};
use glass_bench_core::prelude::*;
use glass_bench_core::{Rect, Scale};
use glass_bench_paint::{Painter, QualityProfile, TextStyle};

use crate::lit_glow::lit_glow;
use crate::theme::Skin;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanSpace {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanPlacement {
    pub area: Rect,
    pub scale: f32,
    pub origin: (f32, f32),
}

impl PlanPlacement {
    pub fn fit(area: Rect, space: PlanSpace) -> PlanPlacement {
        let scale = (area.w / space.width.max(f32::EPSILON))
            .min(area.h / space.height.max(f32::EPSILON))
            .max(0.0);
        PlanPlacement {
            area,
            scale,
            origin: (
                area.x + (area.w - space.width * scale) * 0.5,
                area.y + (area.h - space.height * scale) * 0.5,
            ),
        }
    }

    pub fn place(&self, plan: Rect) -> Rect {
        Rect::new(
            self.origin.0 + plan.x * self.scale,
            self.origin.1 + plan.y * self.scale,
            plan.w * self.scale,
            plan.h * self.scale,
        )
    }
}

pub fn touch_target(rect: Rect, scale: &Scale) -> Rect {
    grown_to(rect, scale.dp(scale.min_touch()))
}

fn grown_to(rect: Rect, min: f32) -> Rect {
    flex(
        rect,
        &FlexStyle::column()
            .justify(Justify::Center)
            .align_items(Align::Center),
        &[Item::sized(rect.w.max(min), rect.h.max(min)).shrink(0.0)],
    )[0]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomTileSpec<'a> {
    pub name: &'a str,
    pub hero: &'a str,
    pub lines: &'a [&'a str],
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomTileLayout {
    pub hit: Rect,
    pub tile: Rect,
    pub focus_ring: Rect,
    pub name: Rect,
    pub hero: Option<Rect>,
    pub lines: Vec<Rect>,
    pub hidden_lines: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomTileLook {
    pub focus: f32,
    pub alarm: f32,
    pub lit: f32,
    pub clock: f32,
}

impl RoomTileLook {
    pub const REST: RoomTileLook = RoomTileLook {
        focus: 0.0,
        alarm: 0.0,
        lit: 0.0,
        clock: 0.0,
    };
}

pub fn room_tile_layout(
    s: &Skin,
    _scale: &Scale,
    placed: Rect,
    spec: &RoomTileSpec,
) -> RoomTileLayout {
    let th = &s.theme;
    let t = &th.plan;
    let hit = grown_to(placed, th.spacing.min_target);
    let lh = th.type_scale.line_height;
    let name_h = th.type_scale.hint * t.name_scale * lh;
    let hero_h = th.type_scale.display * t.hero_scale * lh;
    let line_h = th.type_scale.hint * t.line_scale * lh;
    let pad = t.pad.min(((hit.h - name_h) * 0.5).max(0.0));
    let inner = flex(
        hit,
        &FlexStyle::column(),
        &[Item::auto(0.0, 0.0).grow(1.0).margin(Edges::all(pad))],
    )[0];
    let step = Edges {
        top: t.gap * 0.5,
        ..Edges::all(0.0)
    };
    let row = |h: f32| Item::auto(0.0, h).height(Dim::Px(h)).shrink(0.0);
    let mut items = vec![row(name_h).max(f32::INFINITY, inner.h)];
    if !spec.hero.is_empty() {
        items.push(row(hero_h).margin(step));
        items.extend(spec.lines.iter().map(|_| row(line_h).margin(step)));
    }
    let placed = flex(inner, &FlexStyle::column(), &items);
    let fits = |r: &&Rect| r.bottom() <= inner.bottom();
    let name = placed[0];
    let hero = placed.get(1).filter(fits).copied();
    let lines: Vec<Rect> = if hero.is_some() {
        placed[2..].iter().take_while(fits).copied().collect()
    } else {
        Vec::new()
    };
    RoomTileLayout {
        hit,
        tile: hit,
        focus_ring: hit.inflate(t.focus_ring_grow),
        name,
        hero,
        hidden_lines: spec.lines.len() - lines.len(),
        lines,
    }
}

pub fn room_tile(
    p: &mut Painter,
    s: &Skin,
    q: &QualityProfile,
    layout: &RoomTileLayout,
    spec: &RoomTileSpec,
    look: &RoomTileLook,
) {
    let th = &s.theme;
    let t = &th.plan;
    let r = layout.tile;
    let radius = t.radius.min(r.w.min(r.h) * 0.5);
    p.fill(r, radius, s.ink(t.fill_alpha));
    lit_glow(p, s, q, r, radius, look.lit, look.clock);
    p.ring(r, radius, th.glass.ring_width, s.paper(th.glass.ring_alpha));
    let ts = &th.type_scale;
    let rt = &th.room_tile;
    p.text(
        layout.name.x,
        layout.name.y,
        spec.name,
        TextStyle::new(ts.hint * t.name_scale, ts.medium, s.txt(rt.name_alpha))
            .width(layout.name.w)
            .lines(1),
    );
    if let Some(h) = layout.hero {
        p.text(
            h.x,
            h.y,
            spec.hero,
            TextStyle::new(ts.display * t.hero_scale, ts.bold, s.txt(1.0))
                .width(h.w)
                .lines(1),
        );
    }
    for (line, rect) in spec.lines.iter().zip(&layout.lines) {
        p.text(
            rect.x,
            rect.y,
            line,
            TextStyle::new(ts.hint * t.line_scale, ts.regular, s.txt(rt.line_alpha))
                .width(rect.w)
                .lines(1),
        );
    }
    let alarm = look.alarm.clamp(0.0, 1.0);
    if alarm > 0.0 {
        p.ring(
            r,
            radius,
            t.alarm_ring_width,
            t.alarm_color.alpha(t.alarm_ring_alpha * alarm),
        );
    }
    let focus = look.focus.clamp(0.0, 1.0);
    if focus > rt.focus_epsilon {
        p.ring(
            layout.focus_ring,
            radius + t.focus_ring_grow,
            t.focus_ring_width,
            th.accent
                .mix(th.paper, 0.5)
                .alpha(t.focus_ring_alpha * focus),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;
    use glass_bench_paint::Quality;

    const SIZES: [(f32, f32); 3] = [(800.0, 480.0), (1280.0, 800.0), (390.0, 844.0)];
    const SPACE: PlanSpace = PlanSpace {
        width: 1000.0,
        height: 700.0,
    };
    const ROOMS: [(&str, [f32; 4]); 5] = [
        ("Kitchen", [20.0, 20.0, 300.0, 240.0]),
        ("Living room", [340.0, 20.0, 400.0, 300.0]),
        ("Hall", [760.0, 20.0, 200.0, 300.0]),
        ("Bedroom", [20.0, 280.0, 300.0, 400.0]),
        ("Bath", [340.0, 340.0, 120.0, 60.0]),
    ];
    const LINES: [&str; 4] = ["Lights on", "Door locked", "Window open", "Motion 2m ago"];

    fn layouts(w: f32, h: f32) -> (Scale, Vec<RoomTileLayout>) {
        let s = Skin::new(Theme::cinema());
        let sc = Scale::fit(w, h, 1080.0, 1500.0);
        let area = Rect::new(0.0, 0.0, sc.width_dp, sc.height_dp);
        let place = PlanPlacement::fit(area, SPACE);
        let out = ROOMS
            .iter()
            .map(|(name, r)| {
                let spec = RoomTileSpec {
                    name,
                    hero: "21.5",
                    lines: &LINES,
                };
                room_tile_layout(
                    &s,
                    &sc,
                    place.place(Rect::new(r[0], r[1], r[2], r[3])),
                    &spec,
                )
            })
            .collect();
        (sc, out)
    }

    #[test]
    fn the_plan_fits_the_area_keeps_its_aspect_and_centres() {
        for (w, h) in SIZES {
            let sc = Scale::fit(w, h, 1080.0, 1500.0);
            let area = Rect::new(0.0, 0.0, sc.width_dp, sc.height_dp);
            let pl = PlanPlacement::fit(area, SPACE);
            let all = pl.place(Rect::new(0.0, 0.0, SPACE.width, SPACE.height));
            assert!(all.x >= area.x - 0.01 && all.right() <= area.right() + 0.01);
            assert!(all.y >= area.y - 0.01 && all.bottom() <= area.bottom() + 0.01);
            assert!((all.w / all.h - SPACE.width / SPACE.height).abs() < 1e-3);
            assert!(
                (all.x - area.x - (area.right() - all.right())).abs() < 0.01
                    || (all.y - area.y - (area.bottom() - all.bottom())).abs() < 0.01
            );
        }
    }

    #[test]
    fn tiles_do_not_overlap_and_content_stays_inside_at_three_sizes() {
        for (w, h) in SIZES {
            let (_, ls) = layouts(w, h);
            for (i, a) in ls.iter().enumerate() {
                for b in &ls[i + 1..] {
                    assert!(!a.tile.intersects(&b.tile), "{w}x{h}");
                }
                let inside = |r: &Rect| {
                    r.x >= a.tile.x - 0.01
                        && r.y >= a.tile.y - 0.01
                        && r.right() <= a.tile.right() + 0.01
                        && r.bottom() <= a.tile.bottom() + 0.01
                };
                assert!(inside(&a.name));
                assert!(a.hero.iter().all(inside));
                assert!(a.lines.iter().all(inside));
                let mut prev = a.name.bottom();
                for r in a.hero.iter().chain(&a.lines) {
                    assert!(r.y >= prev - 0.01, "rows overlap at {w}x{h}");
                    prev = r.bottom();
                }
            }
        }
    }

    #[test]
    fn status_lines_drop_from_the_bottom_as_the_tile_shrinks() {
        let s = Skin::new(Theme::cinema());
        let sc = Scale::fit(1280.0, 800.0, 1080.0, 1500.0);
        let spec = RoomTileSpec {
            name: "Kitchen",
            hero: "21.5",
            lines: &LINES,
        };
        let mut shown = Vec::new();
        let mut h = 700.0;
        while h > 40.0 {
            let l = room_tile_layout(&s, &sc, Rect::new(0.0, 0.0, 400.0, h), &spec);
            assert_eq!(l.lines.len() + l.hidden_lines, LINES.len());
            if l.hero.is_none() {
                assert!(l.lines.is_empty());
            }
            shown.push(l.lines.len());
            h -= 10.0;
        }
        assert_eq!(shown[0], LINES.len());
        assert_eq!(*shown.last().unwrap(), 0);
        assert!(shown.windows(2).all(|w| w[1] <= w[0]));
        let tall = room_tile_layout(&s, &sc, Rect::new(0.0, 0.0, 400.0, 700.0), &spec);
        let drawn: Vec<usize> = (0..tall.lines.len()).collect();
        assert_eq!(drawn, (0..LINES.len()).collect::<Vec<_>>());
    }

    #[test]
    fn a_tile_never_drops_below_the_platform_touch_target() {
        for (w, h) in SIZES {
            let sc = Scale::fit(w, h, 1080.0, 1500.0);
            let (_, ls) = layouts(w, h);
            for l in ls {
                assert!(l.hit.w >= sc.dp(sc.min_touch()) - 0.01);
                assert!(l.hit.h >= sc.dp(sc.min_touch()) - 0.01);
            }
            let tiny = touch_target(Rect::new(100.0, 100.0, 5.0, 5.0), &sc);
            assert!((tiny.w - 44.0).abs() < 0.01 && (tiny.h - 44.0).abs() < 0.01);
            assert_eq!(tiny.center(), (102.5, 102.5));
        }
    }

    #[test]
    fn a_tiny_tile_still_keeps_its_name_inside() {
        let s = Skin::new(Theme::cinema());
        let sc = Scale::fit(390.0, 844.0, 1080.0, 1500.0);
        let spec = RoomTileSpec {
            name: "Bath",
            hero: "21",
            lines: &LINES,
        };
        let l = room_tile_layout(&s, &sc, Rect::new(10.0, 10.0, 20.0, 10.0), &spec);
        assert!(l.name.h <= l.tile.h && l.name.bottom() <= l.tile.bottom() + 0.01);
        assert_eq!(l.hidden_lines, LINES.len());
    }

    #[test]
    fn the_alarm_ring_is_drawn_in_its_own_colour_and_focus_ring_sits_outside() {
        let s = Skin::new(Theme::cinema());
        let q = Quality::High.profile();
        let (_, ls) = layouts(1280.0, 800.0);
        let l = &ls[0];
        let spec = RoomTileSpec {
            name: "Kitchen",
            hero: "21.5",
            lines: &LINES,
        };
        let draw = |look: RoomTileLook| {
            let mut p = Painter::new(1280.0, 800.0);
            room_tile(&mut p, &s, &q, l, &spec, &look);
            p
        };
        let rest = draw(RoomTileLook::REST);
        let alarm = draw(RoomTileLook {
            alarm: 1.0,
            ..RoomTileLook::REST
        });
        assert_eq!(alarm.ring_rects().len(), rest.ring_rects().len() + 1);
        let t = &s.theme.plan;
        assert!(t.alarm_ring_alpha > 0.5 && t.alarm_ring_width >= 2.0);
        let focus = draw(RoomTileLook {
            focus: 1.0,
            alarm: 1.0,
            ..RoomTileLook::REST
        });
        assert_eq!(focus.ring_rects().len(), alarm.ring_rects().len() + 1);
        let rings = focus.ring_rects();
        let outer = rings.last().unwrap();
        assert!(outer.x < l.tile.x && outer.right() > l.tile.right());
        assert!(alarm.text_runs().contains(&"Kitchen".to_string()));
    }

    #[test]
    fn lit_adds_one_glow_under_the_text() {
        let s = Skin::new(Theme::cinema());
        let q = Quality::High.profile();
        let (_, ls) = layouts(1280.0, 800.0);
        let spec = RoomTileSpec {
            name: "Kitchen",
            hero: "21.5",
            lines: &[],
        };
        let mut off = Painter::new(1280.0, 800.0);
        room_tile(&mut off, &s, &q, &ls[0], &spec, &RoomTileLook::REST);
        let mut on = Painter::new(1280.0, 800.0);
        let look = RoomTileLook {
            lit: 1.0,
            ..RoomTileLook::REST
        };
        room_tile(&mut on, &s, &q, &ls[0], &spec, &look);
        assert_eq!(on.item_count(), off.item_count() + 1);
    }
}
