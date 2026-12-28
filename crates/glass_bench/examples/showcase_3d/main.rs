mod showcase;

use anyhow::{Context, Result, bail};
use glass_bench::core::input::{Event, KeyName};
use glass_bench::render::image_out::write_png;
use glass_bench::winit_run::{self, Flow, FrameTimes, Options, WindowApp};
use glass_bench::{Gpu, Painter, Renderer};
use showcase::{Showcase, Switch, scale_for};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const USAGE: &str = "usage: showcase_3d [--stills DIR | --check] [--software] [--seconds N]

Opens a window with six 3D scenes and a panel that switches each effect.
Drag to turn, wheel or pinch to zoom, right drag to move.
Keys: 1 to 6 scene, t path tracing, m motion, v view mode, r reset camera, h hide panel, Esc quit.

  --stills DIR   write every scene to PNG without a window
  --check        time every scene and effect without a window
  --software     use the CPU renderer
  --seconds N    close the window after N seconds";

const SIZES: [(u32, u32); 2] = [(1280, 800), (390, 844)];
const TIMED: [u32; 2] = [1920, 1080];
const TIMED_FRAMES: usize = 40;

struct App {
    demo: Showcase,
    events: Vec<Event>,
    close: bool,
    last: Instant,
}

impl WindowApp for App {
    fn resized(&mut self, width: u32, height: u32, scale_factor: f64) {
        self.demo.scale = scale_for(width as f32, height as f32, scale_factor as f32);
    }

    fn input(&mut self, event: Event) {
        self.close |= matches!(
            event,
            Event::Key {
                key: KeyName::Escape,
                down: true,
                ..
            }
        );
        self.events.push(event);
    }

    fn frame(&mut self, r: &mut Renderer, dt: f32, width: f32, height: f32) -> Painter {
        let events = std::mem::take(&mut self.events);
        self.demo.frame(r, &events, dt, width, height)
    }

    fn after(&mut self, _r: &mut Renderer, _times: FrameTimes) {
        let ms = self.last.elapsed().as_secs_f32() * 1000.0;
        self.last = Instant::now();
        if self.demo.animating() {
            self.demo.timed(ms);
        }
    }

    fn needs_redraw(&self) -> bool {
        self.demo.animating() || !self.events.is_empty()
    }

    fn flow(&self) -> Flow {
        if self.close {
            Flow::Exit
        } else {
            Flow::Continue
        }
    }
}

fn stills(r: &mut Renderer, out: &PathBuf) -> Result<()> {
    std::fs::create_dir_all(out)?;
    for (w, h) in SIZES {
        let mut demo = Showcase::new(scale_for(w as f32, h as f32, 1.0));
        for i in 0..demo.exhibits.len() {
            demo.open(i);
            demo.time = 2.1;
            let name = demo.exhibit().name.to_lowercase();
            let mut write = |demo: &mut Showcase, kind: &str| -> Result<()> {
                let path = out.join(format!("{name}{kind}-{w}x{h}.png"));
                let rgba = demo.still(r, w, h)?;
                write_png(&path, w, h, &rgba)?;
                println!("wrote {}: {}", path.display(), demo.status());
                Ok(())
            };
            write(&mut demo, "")?;
            demo.set(Switch::PathTracing, true);
            if demo.viewer().unsupported().is_none() && w > h {
                write(&mut demo, "-traced")?;
            }
        }
    }
    Ok(())
}

fn check(r: &mut Renderer) -> Result<()> {
    println!("adapter: {}", r.gpu.adapter_name());
    let [w, h] = TIMED.map(|v| v as f32);
    let mut demo = Showcase::new(scale_for(w, h, 1.0));
    let mut time = |demo: &mut Showcase| -> Result<f64> {
        let mut frames = Vec::new();
        for _ in 0..TIMED_FRAMES {
            let began = Instant::now();
            let p = demo.frame(r, &[], 1.0 / 60.0, w, h);
            r.render(&p)?;
            r.wait_idle();
            frames.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        frames.sort_by(f64::total_cmp);
        Ok(frames[TIMED_FRAMES / 2])
    };
    for i in 0..demo.exhibits.len() {
        demo.open(i);
        let all = time(&mut demo)?;
        println!(
            "{}: {} triangles, {all:.2} ms at {w}x{h}",
            demo.exhibit().name,
            demo.exhibit().scene.triangles()
        );
        for switch in Switch::ALL
            .into_iter()
            .filter(|s| !matches!(s, Switch::Motion | Switch::PathTracing))
        {
            if demo.is_on(switch) {
                demo.set(switch, false);
                println!(
                    "  without {}: {:.2} ms",
                    switch.name().to_lowercase(),
                    time(&mut demo)?
                );
                demo.set(switch, true);
            }
        }
        demo.set(Switch::PathTracing, true);
        println!(
            "  path tracing: {}",
            demo.viewer().unsupported().unwrap_or("yes")
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    env_logger::init();
    let (mut out, mut checking, mut software, mut seconds) = (None, false, false, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--stills" => {
                out = Some(PathBuf::from(
                    args.next().context("--stills needs a folder")?,
                ))
            }
            "--check" => checking = true,
            "--software" => software = true,
            "--seconds" => {
                seconds = Some(args.next().context("--seconds needs a number")?.parse()?)
            }
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            other => bail!("unknown argument {other}\n{USAGE}"),
        }
    }
    if out.is_some() || checking {
        let gpu = if software {
            Gpu::software()?
        } else {
            Gpu::headless()?
        };
        let mut r = Renderer::new(Arc::new(gpu))?;
        return match out {
            Some(out) => stills(&mut r, &out),
            None => check(&mut r),
        };
    }
    let app = App {
        demo: Showcase::new(scale_for(1280.0, 800.0, 1.0)),
        events: Vec::new(),
        close: false,
        last: Instant::now(),
    };
    let options = Options {
        title: "glass_bench 3D showcase".into(),
        size: Some((1280, 800)),
        software,
        max_seconds: seconds,
        ..Options::default()
    };
    winit_run::run(app, options)?;
    Ok(())
}
