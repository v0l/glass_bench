use glass_bench::core::input::{Event, KeyName};
use glass_bench::winit_run::{self, Flow, FrameTimes, Options, WindowApp};
use glass_bench::{Key, Painter, Renderer};
use winit::event::WindowEvent;

pub trait Demo {
    fn key(&mut self, key: Key);
    fn frame(&mut self, r: &mut Renderer, dt: f32, w: f32, h: f32) -> Painter;
    fn after(&mut self, _r: &mut Renderer, _encode_ms: f32, _present_ms: f32, _total_ms: f32) {}
}

struct Adapter<D: Demo>(D);

impl<D: Demo> WindowApp for Adapter<D> {
    fn event(&mut self, event: &WindowEvent) -> Flow {
        match event {
            WindowEvent::KeyboardInput { event, .. }
                if event.state == winit::event::ElementState::Pressed
                    && event.logical_key
                        == winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape) =>
            {
                Flow::Exit
            }
            _ => Flow::Continue,
        }
    }

    fn input(&mut self, event: Event) {
        let Event::Key {
            key, down: true, ..
        } = event
        else {
            return;
        };
        match key {
            KeyName::Left => self.0.key(Key::Left),
            KeyName::Right => self.0.key(Key::Right),
            KeyName::Up => self.0.key(Key::Up),
            KeyName::Down => self.0.key(Key::Down),
            KeyName::Enter => self.0.key(Key::Select),
            _ => {}
        }
    }

    fn frame(&mut self, r: &mut Renderer, dt: f32, w: f32, h: f32) -> Painter {
        self.0.frame(r, dt, w, h)
    }

    fn after(&mut self, r: &mut Renderer, t: FrameTimes) {
        self.0.after(r, t.encode_ms, t.present_ms, t.total_ms);
    }
}

pub fn run_window(demo: impl Demo) {
    let opts = Options {
        title: "glass_bench".to_string(),
        ..Options::default()
    };
    winit_run::run(Adapter(demo), opts).unwrap();
}
