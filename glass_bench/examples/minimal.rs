use std::sync::Arc;

use glass_bench::core::nav::NavStack;
use glass_bench::render::image_out::write_png;
use glass_bench::widgets::{Align, Id, Look, Query, Responses, Role, Space, Tree, Ui};
use glass_bench::{Gpu, Painter, Rect, Renderer, Scale};

struct Model {
    autoplay: bool,
    volume: f32,
}

fn screen(t: &mut Tree, r: &Responses, m: &mut Model) {
    let (autoplay, volume) = (Id::new("autoplay"), Id::new("volume"));
    if r.changed(autoplay) {
        m.autoplay = r.value(autoplay) > 0.5;
    }
    if r.changed(volume) {
        m.volume = r.value(volume);
    }
    t.col().gap(Space::Md).pad(Space::Lg).align(Align::Stretch);
    t.label("Minimal").role(Role::Title);
    t.panel().gap(Space::Sm);
    t.list_row(Id::new("r1"));
    t.label("Autoplay").flex(1.0);
    t.toggle(autoplay, m.autoplay);
    t.end();
    t.list_row(Id::new("r2"));
    t.label("Volume").flex(1.0);
    t.slider(volume, m.volume, 0.0, 1.0, 0.1).w(320.0);
    t.end();
    t.end();
    t.button(Id::new("ok"), "Done");
    t.end();
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or("out/minimal.png".into());
    let mut r = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    let scale = Scale::fit(1280.0, 720.0, 1080.0, 1500.0);
    let mut ui = Ui::new(Look::cinema(), scale);
    let mut nav = NavStack::new(0u32);
    let mut model = Model {
        autoplay: true,
        volume: 0.6,
    };
    let mut build = |t: &mut Tree, resp: &Responses, _: &Query| screen(t, resp, &mut model);
    for _ in 0..3 {
        ui.frame(&mut nav, &[], 1.0 / 60.0, &mut r, &mut build);
    }
    let mut p = Painter::new(1280.0, 720.0);
    p.fill(Rect::new(0.0, 0.0, 1280.0, 720.0), 0.0, ui.look.theme.ink);
    p.snapshot_backdrop();
    ui.paint(&mut p);
    r.render(&p).unwrap();
    let (w, h, rgba) = r.read_rgba().unwrap();
    write_png(std::path::Path::new(&out), w, h, &rgba).unwrap();
}
