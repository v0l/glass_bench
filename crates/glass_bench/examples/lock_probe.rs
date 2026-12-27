#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod common {
    pub mod wayland_report;
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod keys {
    use glass_bench::core::input::{Event, KeyName};
    use glass_bench::lock_run::{Flow, WindowApp};
    use glass_bench::{Color, Painter, Rect, Renderer};

    #[derive(Default)]
    pub struct Keys {
        pub crash: bool,
        pub presses: u32,
        pub unlock: bool,
    }

    impl WindowApp for Keys {
        fn input(&mut self, event: Event) {
            if matches!(event, Event::PointerButton { down: true, .. }) {
                self.presses += 1;
            }
            if let Event::Key {
                key,
                down: true,
                repeat: false,
                ..
            } = event
            {
                self.presses += 1;
                if key == KeyName::Enter {
                    assert!(!self.crash, "crashing on request with the session locked");
                    self.unlock = true;
                }
            }
        }

        fn frame(&mut self, _: &mut Renderer, _: f32, width: f32, height: f32) -> Painter {
            let mut p = Painter::new(width, height);
            let grey = 0.1 + (self.presses % 8) as f32 * 0.1;
            p.fill(
                Rect::new(0.0, 0.0, width, height),
                0.0,
                Color::new(grey, grey, grey, 1.0),
            );
            p
        }

        fn flow(&self) -> Flow {
            if self.unlock {
                Flow::Exit
            } else {
                Flow::Continue
            }
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
const USAGE: &str = "[--software] [--json] [--seconds S | --keys [--crash]]";

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
#[derive(Default)]
struct Args {
    software: bool,
    json: bool,
    keys: bool,
    crash: bool,
    seconds: Option<f32>,
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
impl Args {
    fn parse(mut argv: impl Iterator<Item = String>) -> Option<Args> {
        let mut a = Args::default();
        while let Some(arg) = argv.next() {
            match arg.as_str() {
                "--software" => a.software = true,
                "--json" => a.json = true,
                "--keys" => a.keys = true,
                "--crash" => a.crash = true,
                "--seconds" => a.seconds = Some(argv.next()?.parse().ok()?),
                _ => return None,
            }
        }
        let mixed = a.keys && a.seconds.is_some() || a.crash && !a.keys;
        (!mixed).then_some(a)
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
fn main() -> anyhow::Result<()> {
    use glass_bench::lock_run::{self, Options};

    env_logger::init();
    let Some(args) = Args::parse(std::env::args().skip(1)) else {
        eprintln!("lock_probe {USAGE}");
        std::process::exit(2);
    };
    let opts = Options {
        software: args.software,
        max_seconds: args.seconds,
        ..Options::default()
    };
    let (report, ending) = if args.keys {
        let crash = args.crash;
        let fonts = glass_bench::FontSet::new("");
        let (done, ending) = lock_run::run_with_fonts(opts, fonts, move |_| keys::Keys {
            crash,
            ..keys::Keys::default()
        })?;
        let presses: u32 = done.apps.iter().map(|a| a.presses).sum();
        eprintln!("presses {presses}");
        (done.report, ending)
    } else {
        lock_run::probe(opts)?
    };
    common::wayland_report::print(&report, args.json);
    eprintln!("ending {ending:?}");
    if report.surfaces.iter().all(|s| s.frames == 0) {
        anyhow::bail!("no surface drew a frame");
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "freebsd")))]
fn main() {}
