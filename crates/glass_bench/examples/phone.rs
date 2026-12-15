#[path = "common/phone_app.rs"]
mod phone_app;

use std::path::Path;
use std::sync::Arc;

use glass_bench::render::image_out::write_png;
use glass_bench::{Gpu, Renderer};

fn main() {
    let out = std::env::args().nth(1).unwrap_or("out".into());
    std::fs::create_dir_all(&out).unwrap();
    let mut r = Renderer::new(Arc::new(Gpu::headless().unwrap())).unwrap();
    for (w, h) in [(390.0, 844.0), (412.0, 900.0)] {
        for (name, page) in [("categories", None), ("advanced", Some("advanced"))] {
            let (pw, ph, rgba) = phone_app::still(&mut r, w, h, page);
            let file = format!("{out}/phone-{name}-{pw}x{ph}.png");
            write_png(Path::new(&file), pw, ph, &rgba).unwrap();
        }
    }
}
