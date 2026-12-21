#![cfg(target_os = "android")]
#![allow(unsafe_code)]

use glass_bench::ui::glass;
use glass_bench::winit_run::{self, Options, WindowApp};
use glass_bench::{Color, Painter, Rect, Renderer, Skin, TextStyle, Theme};
use winit::platform::android::EventLoopBuilderExtAndroid;

struct Hello {
    skin: Skin,
}

impl WindowApp for Hello {
    fn frame(&mut self, _r: &mut Renderer, _dt: f32, w: f32, h: f32) -> Painter {
        let mut p = Painter::new(w, h);
        p.fill(Rect::new(0.0, 0.0, w, h), 0.0, self.skin.theme.ink);
        let card = Rect::new(w * 0.1, h * 0.3, w * 0.8, h * 0.2);
        p.gradient(
            card,
            40.0,
            Color::new(0.2, 0.3, 0.8, 1.0),
            Color::BLACK,
            h * 0.2,
        );
        glass(&mut p, &self.skin, card, 40.0, 0.2);
        p.text(
            card.x + 40.0,
            card.y + 60.0,
            "glass_bench on Android",
            TextStyle::new(56.0, 700, self.skin.paper(1.0)).width(card.w - 80.0),
        );
        p
    }
}

#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("glassbench"),
    );
    let mut builder = winit::event_loop::EventLoop::builder();
    builder.with_android_app(app);
    let el = builder.build().unwrap();
    let opts = Options {
        title: "glass_bench".to_string(),
        ..Options::default()
    };
    let hello = Hello {
        skin: Skin::new(Theme::cinema()),
    };
    if let Err(e) = winit_run::run_on(el, hello, opts) {
        log::error!("run failed: {e:#}");
    }
}
