#![allow(unsafe_code)]

mod counting {
    include!("common/counting.rs");
}
#[path = "common/widgets_scene.rs"]
#[allow(dead_code)]
mod widgets_scene;

use std::sync::Arc;
use std::time::Instant;

use counting::{Counting, Series, allocs};
use glass_bench::core::nav::NavStack;
use glass_bench::widgets::{Id, Look, Query, Responses, Tree, Ui};
use glass_bench::{Gpu, Painter, Quality, Renderer, Scale};

#[global_allocator]
static A: Counting = Counting;

fn report(name: &str, s: &Series) {
    println!(
        "{name:<40} p50 {:>8.1} us  p99 {:>8.1} us  ({:.4}% of 16.7 ms at p50)",
        s.pct(0.5) * 1e6,
        s.pct(0.99) * 1e6,
        s.pct(0.5) / 0.0166667 * 100.0
    );
}

fn run(
    name: &str,
    r: &mut Renderer,
    q: Quality,
    frames: usize,
    build: &mut dyn FnMut(&mut Tree, &Responses, &Query),
) {
    let scale = Scale::fit(1280.0, 720.0, 1080.0, 1500.0);
    let mut ui = Ui::new(Look::cinema().with_quality(q), scale);
    let mut nav = NavStack::new(0u32);
    r.quality = q;
    for _ in 0..10 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, build);
        ui.paint_ops();
    }
    let (mut frame, mut paint, mut render) =
        (Series::default(), Series::default(), Series::default());
    let mut steady_allocs = 0;
    let mut items = 0;
    for _ in 0..frames {
        let a0 = allocs();
        let t0 = Instant::now();
        ui.frame(&mut nav, &[], 1.0 / 60.0, r, build);
        let t1 = Instant::now();
        ui.paint_ops();
        let t2 = Instant::now();
        steady_allocs = allocs() - a0;
        let mut p = Painter::new(1280.0, 720.0);
        glass_bench::widgets::replay_ops(&ui.ops, &ui.ops_text, &mut p, scale.factor);
        items = p.item_count();
        let t3 = Instant::now();
        r.render(&p).unwrap();
        let t4 = Instant::now();
        frame.push((t1 - t0).as_secs_f64());
        paint.push((t2 - t1).as_secs_f64());
        render.push((t4 - t3).as_secs_f64());
        let _ = t3;
    }
    println!(
        "-- {name} {q:?}: {} nodes, {} painter items, {} effect passes, {} allocs in last frame",
        ui.tree.nodes.len(),
        items,
        ui.cost.passes(),
        steady_allocs
    );
    report("frame (build measure place route anim)", &frame);
    report("paint to ops", &paint);
    report("renderer CPU (noop gpu)", &render);
}

fn main() {
    let frames: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);
    let mut r = Renderer::new(Arc::new(Gpu::noop().unwrap())).unwrap();
    let mut screen = glass_bench::widgets::SettingsScreen::new(widgets_scene::model());
    screen.fill = false;
    screen.open("display");
    let mut settings = |t: &mut Tree, _: &Responses, _: &Query| {
        let count = screen.row_count();
        t.col().align(glass_bench::widgets::Align::Stretch);
        screen.build(t, (0, count));
        t.end();
    };
    let list = Id::new("list");
    let mut rows = |t: &mut Tree, _: &Responses, q: &Query| {
        let (lo, hi) = q.window(list, 2000, 56.0);
        t.vlist(list, 2000, 56.0, (lo, hi));
        for _ in lo..hi {
            t.button(Id::NONE, "Row");
        }
        t.end();
    };
    let theme = Look::cinema().theme;
    let mut drawer = glass_bench::widgets::Drawer::new(Id::new("drawer"));
    drawer.open(&theme);
    let mut drawer_build = |t: &mut Tree, _: &Responses, q: &Query| {
        let spec = glass_bench::widgets::DrawerSpec::new("Queue", 2000, 56.0)
            .sub_line("Up next")
            .meter(0.4)
            .row_gap(6.0);
        drawer.build(t, q, &theme, &spec, &mut |t, _| {
            t.list_row(Id::NONE).h(50.0);
            t.label("Item").flex(1.0);
            t.end();
        });
    };
    let only = std::env::args().nth(2);
    let wanted = |n: &str| only.as_deref().is_none_or(|o| o == n);
    for q in [Quality::High, Quality::Medium, Quality::Low] {
        if wanted("settings") {
            run("settings", &mut r, q, frames, &mut settings);
        }
        if wanted("rows") {
            run("2000 row list", &mut r, q, frames, &mut rows);
        }
        if wanted("drawer") {
            run("drawer", &mut r, q, frames, &mut drawer_build);
        }
    }
}
