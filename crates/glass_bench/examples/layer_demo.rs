#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod common {
    pub mod layer_args;
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod demo {
    use glass_bench::core::input::{Event, KeyName};
    use glass_bench::core::nav::NavStack;
    use glass_bench::core::text_field::TextState;
    use glass_bench::core::text_focus::{KeyboardHint, KeyboardRequest};
    use glass_bench::layer_run::{Flow, WindowApp};
    use glass_bench::ui::theme::{Framed, corner};
    use glass_bench::widgets::{Align, Id, Look, Query, Responses, Role, Space, Tree, Ui};
    use glass_bench::{Painter, Rect, Renderer, Scale, SizeClass};

    pub struct Demo {
        overlay: bool,
        ui: Ui,
        nav: NavStack<u32>,
        events: Vec<Event>,
        pub presses: u32,
        pub repeats: u32,
        close: bool,
    }

    impl Demo {
        pub fn new(overlay: bool) -> Demo {
            Demo {
                overlay,
                ui: Ui::new(Look::cinema(), Scale::fit(1.0, 1.0, 1.0, 1.0)),
                nav: NavStack::new(0),
                events: Vec::new(),
                presses: 0,
                repeats: 0,
                close: false,
            }
        }

        pub fn text(&self) -> &str {
            self.ui.field_text(field())
        }
    }

    fn field() -> Id {
        Id::new("field")
    }

    fn close() -> Id {
        Id::new("close")
    }

    fn screen(t: &mut Tree, overlay: bool, compact: bool, presses: u32) {
        if overlay {
            t.col().gap(Space::Md).pad(Space::Lg).align(Align::Stretch);
            t.label("Overlay").role(Role::Title);
            t.field(field(), "Type here");
            t.button(close(), "Close");
        } else {
            t.row().gap(Space::Md).pad(Space::Sm).align(Align::Center);
            if !compact {
                t.label("Bar").role(Role::Title);
            }
            t.field(field(), "Search").flex(1.0);
            if !compact {
                t.button(Id::new("count"), &format!("Pressed {presses}"));
            }
            t.button(close(), "Close");
        }
        t.end();
    }

    impl WindowApp for Demo {
        fn resized(&mut self, width: u32, height: u32, scale_factor: f64) {
            let factor = scale_factor as f32;
            self.ui.scale = Scale {
                factor,
                width_dp: width as f32 / factor,
                height_dp: height as f32 / factor,
            };
        }

        fn input(&mut self, event: Event) {
            if let Event::Key {
                key,
                down: true,
                repeat,
                ..
            } = event
            {
                self.repeats += u32::from(repeat);
                self.close |= key == KeyName::Escape;
            }
            self.events.push(event);
        }

        fn keyboard_requests(&mut self) -> Vec<KeyboardRequest> {
            self.ui.text.drain_requests()
        }

        fn text_input(&self) -> Option<(KeyboardHint, TextState)> {
            self.ui.text_input()
        }

        fn ime_caret(&self) -> Option<Rect> {
            self.ui.ime_caret()
        }

        fn copied(&mut self) -> Option<String> {
            self.ui.clipboard_out.take()
        }

        fn paste_requested(&mut self) -> bool {
            std::mem::take(&mut self.ui.want_paste)
        }

        fn paste(&mut self, text: &str) {
            self.ui.paste(text);
        }

        fn frame(&mut self, r: &mut Renderer, dt: f32, width: f32, height: f32) -> Painter {
            let events = std::mem::take(&mut self.events);
            let (overlay, presses) = (self.overlay, self.presses);
            let compact = self.ui.scale.size_class() == SizeClass::Compact;
            let mut build =
                |t: &mut Tree, _: &Responses, _: &Query| screen(t, overlay, compact, presses);
            self.ui.frame(&mut self.nav, &events, dt, r, &mut build);
            self.presses += u32::from(self.ui.responses.get(Id::new("count")).clicked);
            self.close |= self.ui.responses.get(close()).clicked;
            let mut p = Painter::new(width, height);
            let theme = &self.ui.look.theme;
            let (radius, back) = if overlay {
                let radius = theme.frame_for(Framed::Panel).radius * self.ui.scale.factor;
                (corner(radius, height * 0.5), theme.ink.alpha(0.75))
            } else {
                (0.0, theme.ink)
            };
            p.fill(Rect::new(0.0, 0.0, width, height), radius, back);
            p.snapshot_backdrop();
            self.ui.paint(&mut p);
            p
        }

        fn needs_redraw(&self) -> bool {
            !self.events.is_empty() || self.ui.needs_redraw()
        }

        fn flow(&self) -> Flow {
            if self.close {
                Flow::Exit
            } else {
                Flow::Continue
            }
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn main() -> anyhow::Result<()> {
    use common::layer_args::{Args, USAGE};

    env_logger::init();
    let Some(args) = Args::parse(std::env::args().skip(1)) else {
        eprintln!("layer_demo {USAGE}");
        std::process::exit(2);
    };
    let overlay = args.overlay;
    let done =
        glass_bench::layer_run::run(args.layer(), args.options("glass_bench demo"), move |_| {
            demo::Demo::new(overlay)
        })?;
    for app in &done.apps {
        println!(
            "text {:?} presses {} repeats {}",
            app.text(),
            app.presses,
            app.repeats
        );
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn main() {}
