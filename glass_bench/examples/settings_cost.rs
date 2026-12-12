use std::sync::Arc;

use glass_bench::core::nav::NavStack;
use glass_bench::core::settings::{Category, Row, SettingsModel};
use glass_bench::widgets::{Look, Query, Responses, SettingsScreen, Tree, Ui};
use glass_bench::{Gpu, Painter, Renderer, Scale};

fn page(rows: usize) -> SettingsModel {
    let rows: Vec<Row> = (0..rows)
        .map(|i| {
            let id = format!("r{i}");
            let label = format!("Setting {i}");
            match i % 5 {
                0 => Row::toggle(&id, &label, i % 2 == 0),
                1 => Row::choice(&id, &label, &["Low", "Medium", "High"], 1),
                2 => Row::number(&id, &label, 4.0, 0.0, 10.0, 1.0),
                3 => Row::text(&id, &label, "Living room"),
                _ => Row::action(&id, &label),
            }
        })
        .collect();
    SettingsModel::new(vec![Category::new("page", "Page", rows)])
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let frames: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(12);
    let rows: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(45);
    let mut r = Renderer::new(Arc::new(Gpu::noop().unwrap())).unwrap();
    let scale = Scale::fit(1280.0, 720.0, 1080.0, 1500.0);
    let mut ui = Ui::new(Look::cinema(), scale);
    let mut nav = NavStack::new(0u32);
    let mut screen = SettingsScreen::new(page(rows));
    screen.open("page");
    let list = screen.list;
    let mut build = |t: &mut Tree, _: &Responses, q: &Query| {
        let n = screen.row_count();
        let win = q.window(list, n, glass_bench::widgets::settings::PITCH_DP);
        screen.build(t, win);
    };
    for _ in 0..frames {
        ui.frame(&mut nav, &[], 1.0 / 60.0, &mut r, &mut build);
        ui.paint_ops();
        let mut p = Painter::new(1280.0, 720.0);
        glass_bench::widgets::replay_ops(&ui.ops, &ui.ops_text, &mut p, scale.factor);
        r.render(&p).unwrap();
    }
}
