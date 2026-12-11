use std::time::Instant;

use glass_bench_core::Rect;
use glass_bench_render::Painter;
use glass_bench_ui::{Skin, Theme, glass, pill_focus};
use glass_bench_widgets::{
    Align, Harness, Id, Look, Query, Responses, Role, Space, Surface, Tree, replay_ops,
};

fn settings(t: &mut Tree) {
    t.col().gap(Space::Md).pad(Space::Lg).align(Align::Start);
    t.label("Settings").role(Role::Title);
    t.col().gap(Space::Sm).surface(Surface::Panel);
    for i in 0..3u32 {
        t.row().gap(Space::Md).align(Align::Center);
        t.label("Row label");
        t.spacer();
        match i {
            0 => {
                t.toggle(Id::new("toggle"), true);
            }
            1 => {
                t.segmented(Id::new("seg"), "Low\nMedium\nHigh", 1);
            }
            _ => {
                t.slider(Id::new("vol"), 0.4, 0.0, 1.0, 0.1).w(300.0);
            }
        }
        t.end();
    }
    t.end();
    t.grid(4).gap(Space::Md);
    for i in 0..8u32 {
        t.button(Id::new("card").index(i), "Card");
    }
    t.end();
    t.end();
}

fn pct(v: &mut [f64], q: f64) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f64 * q).round() as usize]
}

fn report(name: &str, mut v: Vec<f64>) {
    let p50 = pct(&mut v, 0.5);
    let p99 = pct(&mut v, 0.99);
    println!(
        "{name:<34} p50 {:>8.1} us  p99 {:>8.1} us  ({:.3}% of 16.7 ms at p50)",
        p50 * 1e6,
        p99 * 1e6,
        p50 / 0.0166667 * 100.0
    );
}

fn run(name: &str, build: &mut dyn FnMut(&mut Tree, &Responses, &Query), frames: usize) {
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    for _ in 0..10 {
        h.step(1.0 / 60.0, build);
        h.ui.paint_ops();
    }
    let mut step = Vec::new();
    let mut ops = Vec::new();
    let mut replay = Vec::new();
    let mut p = Painter::new(1280.0, 720.0);
    for _ in 0..frames {
        let t0 = Instant::now();
        h.step(1.0 / 60.0, build);
        let t1 = Instant::now();
        h.ui.paint_ops();
        let t2 = Instant::now();
        p = Painter::new(1280.0, 720.0);
        replay_ops(&h.ui.ops, &h.ui.ops_text, &mut p, 1.0);
        let t3 = Instant::now();
        step.push((t1 - t0).as_secs_f64());
        ops.push((t2 - t1).as_secs_f64());
        replay.push((t3 - t2).as_secs_f64());
    }
    println!(
        "-- {name}: {} nodes, {} ops, {} painter items",
        h.ui.tree.nodes.len(),
        h.ui.ops.len(),
        p.item_count()
    );
    report("build+measure+place+route+anim", step);
    report("paint to draw ops", ops);
    report("replay into Painter", replay);
}

fn direct_settings(skin: &Skin, p: &mut Painter) {
    let r = |x, y, w, h| Rect::new(x, y, w, h);
    glass(p, skin, r(40.0, 100.0, 1100.0, 300.0), 20.0, 0.3);
    for i in 0..3 {
        let y = 110.0 + i as f32 * 90.0;
        pill_focus(p, skin, r(60.0, y, 1060.0, 80.0), 12.0, 0.0, 0.035, 14.0);
    }
    for i in 0..8 {
        let x = 40.0 + (i % 4) as f32 * 280.0;
        let y = 420.0 + (i / 4) as f32 * 100.0;
        pill_focus(p, skin, r(x, y, 260.0, 88.0), 44.0, 0.0, 0.0, 36.0);
    }
}

fn main() {
    let frames: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);
    let mut a = |t: &mut Tree, _: &Responses, _: &Query| settings(t);
    run("settings sketch", &mut a, frames);
    let list = Id::new("list");
    let mut b = |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 2000, 56.0);
        t.vlist(list, 2000, 56.0, (lo, hi));
        for _ in lo..hi {
            t.button(Id::NONE, "Row");
        }
        t.end();
    };
    run("2000 row virtual list", &mut b, frames);
    let skin = Skin::new(Theme::cinema());
    let mut v = Vec::new();
    for _ in 0..frames {
        let t0 = Instant::now();
        let mut p = Painter::new(1280.0, 720.0);
        direct_settings(&skin, &mut p);
        v.push(t0.elapsed().as_secs_f64());
        std::hint::black_box(&p);
    }
    println!("-- direct free functions, same 12 surfaces, hand rects");
    report("painter calls only", v);
}
