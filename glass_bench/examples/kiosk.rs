#[path = "common/kiosk_app.rs"]
mod kiosk_app;

use std::path::Path;
use std::sync::Arc;

use glass_bench::render::image_out::write_png;
use glass_bench::{Gpu, Renderer};

fn main() {
    let out = std::env::args().nth(1).unwrap_or("out".into());
    std::fs::create_dir_all(&out).unwrap();
    let mut r = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
        for (name, screen) in [("home", kiosk_app::HOME), ("list", kiosk_app::LIST)] {
            let (pw, ph, rgba) = kiosk_app::still(&mut r, w, h, screen);
            let file = format!("{out}/kiosk-{name}-{pw}x{ph}.png");
            write_png(Path::new(&file), pw, ph, &rgba).unwrap();
        }
    }
}
