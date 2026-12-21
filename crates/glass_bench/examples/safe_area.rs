use glass_bench::winit_run::{self, Options, Ready, WindowApp};
use glass_bench::{Color, Painter, Rect, Renderer};

#[derive(Default)]
struct Probe {
    safe_dp: [f32; 4],
    scale: f64,
}

impl WindowApp for Probe {
    fn ready(&mut self, ready: &Ready) {
        self.safe_dp = ready.safe_dp;
        self.scale = ready.window.scale_factor();
        eprintln!(
            "safe_area ready {}x{} scale {} insets_dp {:?}",
            ready.width, ready.height, self.scale, self.safe_dp
        );
    }

    fn resized(&mut self, width: u32, height: u32, scale_factor: f64) {
        self.scale = scale_factor;
        eprintln!("safe_area resized {width}x{height} scale {scale_factor}");
    }

    fn safe_area(&mut self, insets_dp: [f32; 4]) {
        self.safe_dp = insets_dp;
        eprintln!("safe_area insets_dp {insets_dp:?}");
    }

    fn frame(&mut self, _r: &mut Renderer, _dt: f32, w: f32, h: f32) -> Painter {
        let s = self.scale as f32;
        let [l, t, rt, b] = self.safe_dp.map(|v| v * s);
        let mut p = Painter::new(w, h);
        p.fill(
            Rect::new(0.0, 0.0, w, h),
            0.0,
            Color::new(0.8, 0.1, 0.1, 1.0),
        );
        p.fill(
            Rect::new(l, t, w - l - rt, h - t - b),
            0.0,
            Color::new(0.1, 0.1, 0.2, 1.0),
        );
        p.fill(
            Rect::new(l, t, w - l - rt, 56.0 * s),
            0.0,
            Color::new(0.1, 0.7, 0.3, 1.0),
        );
        p
    }
}

fn main() {
    let opts = Options {
        title: "safe_area".to_string(),
        ..Options::default()
    };
    winit_run::run(Probe::default(), opts).unwrap();
}
