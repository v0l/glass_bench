#![cfg(target_os = "android")]
#![allow(unsafe_code)]

use glasswork::winit_run::{self, Options};
use glasswork_games_demo::app::{App, TITLE};
use glasswork_games_demo::course::Course;
use winit::platform::android::EventLoopBuilderExtAndroid;

#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("games_demo"),
    );
    let mut builder = winit::event_loop::EventLoop::builder();
    builder.with_android_app(app);
    let el = builder.build().expect("event loop");
    let store = glasswork_game::store::Store::default_dir("glasswork-games-demo")
        .and_then(|dir| glasswork_game::store::Store::open(dir).ok());
    let courses = Course::all().expect("courses");
    let mut app = App::with_store(courses, store).expect("app");
    let window = Window {
        app,
        events: Vec::new(),
        mobile_pads: None,
    };
    let options = Options {
        title: TITLE.into(),
        size: Some((1280, 720)),
        ..Options::default()
    };
    if let Err(e) = winit_run::run_on(el, window, options) {
        log::error!("run failed: {e:#}");
    }
}

struct Window {
    app: App,
    events: Vec<glasswork::core::input::Event>,
    mobile_pads: Option<Box<glasswork::mobile_pads::MobilePads>>,
}

impl glasswork::winit_run::WindowApp for Window {
    fn set_pads(&mut self, pads: Option<Box<glasswork::mobile_pads::MobilePads>>) {
        self.mobile_pads = pads;
    }

    fn input(&mut self, event: glasswork::core::input::Event) {
        self.events.push(event);
    }

    fn frame(
        &mut self,
        r: &mut glasswork::Renderer,
        dt: f32,
        width: f32,
        height: f32,
    ) -> glasswork::Painter {
        if let Some(pads) = &mut self.mobile_pads {
            let lines = pads.poll(
                std::slice::from_mut(&mut self.app.controls),
                App::pad_slot(),
            );
            for line in lines {
                log::info!("{line}");
            }
            self.app.look_stick(self.app.controls.look(), dt);
        }
        let events = std::mem::take(&mut self.events);
        self.app.frame(r, &events, dt, width, height)
    }
}
