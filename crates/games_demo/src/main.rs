use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand, ValueEnum};
use flexi_logger::{
    Cleanup, Criterion, Duplicate, FileSpec, LogSpecification, Logger, LoggerHandle, Naming,
};
use glasswork::core::input::{Event, KeyName};
use glasswork::winit_run::{self, Options, WindowApp};
use glasswork::{Painter, Renderer};
use glasswork_game::gamepad::Pads;
use glasswork_game::level::Level;
use glasswork_games_demo::app::App;
use glasswork_games_demo::headless::{self, Report, Run, STEPS_PER_SECOND};
use glasswork_games_demo::levels;
use glasswork_games_demo::script::Script;
use glasswork_games_demo::world::{Demo, RigKind};
use std::path::{Path, PathBuf};

const APP: &str = "glasswork-games-demo";
const LOG_BYTES: u64 = 1 << 20;
const LOG_FILES: usize = 3;
const PAD_WAIT_MS: u64 = 250;

#[derive(Clone, Copy, ValueEnum)]
enum Picked {
    Walk,
    Sandbox,
    Map,
}

impl From<Picked> for Demo {
    fn from(p: Picked) -> Demo {
        match p {
            Picked::Walk => Demo::Walk,
            Picked::Sandbox => Demo::Sandbox,
            Picked::Map => Demo::Map,
        }
    }
}

#[derive(Parser)]
#[command(name = "games_demo", about = "Small games on glasswork", version)]
struct Cli {
    #[arg(long, global = true, help = "Folder for the rotating log")]
    log_dir: Option<PathBuf>,
    #[arg(long, help = "Draw with the software adapter")]
    software: bool,
    #[arg(long, help = "Close the window after this long")]
    seconds: Option<f32>,
    #[arg(long, value_enum, help = "Open the window in this demo")]
    demo: Option<Picked>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Play a demo without a window from a script")]
    Run {
        #[arg(value_enum)]
        demo: Picked,
        #[arg(long, default_value_t = 180)]
        steps: u32,
        #[arg(long, default_value_t = STEPS_PER_SECOND)]
        every: u32,
        #[arg(
            long,
            default_value = "",
            help = "STEP:VERB=VALUE words: down=w up=w press=c tap=x,y drag=x,y,x,y touch=id,start|move|end,x,y"
        )]
        script: String,
        #[arg(long, value_parser = size, default_value = "1280x720")]
        size: Vec<[u32; 2]>,
        #[arg(long, help = "Write a still per size here")]
        out: Option<PathBuf>,
        #[arg(long, help = "Level file instead of the built in one")]
        level: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Print the demos, cameras, levels and gamepads")]
    Info,
}

fn size(text: &str) -> Result<[u32; 2], String> {
    text.split_once('x')
        .and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?]))
        .filter(|s| s.iter().all(|v| *v > 0))
        .ok_or_else(|| format!("{text:?} is not WIDTHxHEIGHT"))
}

fn spec(level: &str) -> String {
    format!("warn, glasswork_games_demo={level}, games_demo={level}")
}

fn start_log(dir: Option<&Path>) -> Result<(LoggerHandle, PathBuf)> {
    let dir = match dir {
        Some(dir) => dir.to_path_buf(),
        None => directories::ProjectDirs::from("", "", APP)
            .context("no data folder on this system")?
            .data_dir()
            .join("logs"),
    };
    let handle = Logger::try_with_env_or_str(spec("info"))?
        .log_to_file(FileSpec::default().directory(&dir).basename("games_demo"))
        .append()
        .rotate(
            Criterion::Size(LOG_BYTES),
            Naming::Numbers,
            Cleanup::KeepLogFiles(LOG_FILES),
        )
        .duplicate_to_stderr(Duplicate::All)
        .format(flexi_logger::detailed_format)
        .start()?;
    std::panic::set_hook(Box::new(|info| {
        let trace = std::backtrace::Backtrace::force_capture();
        log::error!("crashed: {info}\n{trace}");
    }));
    log::info!(
        "games_demo {} on {} {}, log folder {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        dir.display()
    );
    Ok((handle, dir))
}

struct Window {
    app: App,
    events: Vec<Event>,
    pads: Option<Pads>,
    seen: Vec<String>,
    log: LoggerHandle,
    verbose: bool,
}

impl WindowApp for Window {
    fn resized(&mut self, width: u32, height: u32, scale_factor: f64) {
        log::info!("window {width}x{height} at scale {scale_factor}");
        self.app.set_density(scale_factor as f32);
    }

    fn event(&mut self, event: &winit::event::WindowEvent) -> winit_run::Flow {
        if let winit::event::WindowEvent::Focused(false) = event {
            self.app.let_go();
        }
        winit_run::Flow::Continue
    }

    fn input(&mut self, event: Event) {
        if let Event::Key {
            key: KeyName::DebugOverlay,
            down: true,
            ..
        } = event
        {
            self.verbose = !self.verbose;
            let level = if self.verbose { "debug" } else { "info" };
            match LogSpecification::parse(spec(level)) {
                Ok(spec) => self.log.set_new_spec(spec),
                Err(e) => log::warn!("log level not changed: {e}"),
            }
        }
        log::debug!("input {event:?}");
        self.events.push(event);
    }

    fn frame(&mut self, r: &mut Renderer, dt: f32, width: f32, height: f32) -> Painter {
        if let Some(pads) = &mut self.pads {
            let look = pads.poll(&mut self.app.controls, App::pad_slot());
            self.app.look_stick(look, dt);
            let names = pads.names();
            if names != self.seen {
                log::info!("gamepads: {names:?}");
                self.seen = names;
            }
        }
        let events = std::mem::take(&mut self.events);
        let painted = self.app.frame(r, &events, dt, width, height);
        if let Some(world) = &self.app.world {
            log::debug!("player {:?} eye {:?}", world.player(), world.shot.eye);
        }
        painted
    }

    fn needs_redraw(&self) -> bool {
        self.app.animating()
    }

    fn wait_ms(&self) -> u64 {
        if self.pads.is_some() { PAD_WAIT_MS } else { 0 }
    }
}

fn open_pads() -> Option<Pads> {
    match Pads::open() {
        Ok(pads) => Some(pads),
        Err(e) => {
            log::warn!("no gamepad support: {e}");
            None
        }
    }
}

fn summary(level: &Level) -> String {
    let (width, depth) = level.size();
    format!("{width}x{depth} m, {} blocks", level.blocks().len())
}

fn info() -> Result<()> {
    for (demo, level) in Demo::ALL.into_iter().zip(levels(None)?) {
        println!("demo {}: {}, {}", demo.key(), demo.title(), summary(&level));
    }
    let cameras: Vec<_> = RigKind::ALL.iter().map(|r| r.name()).collect();
    println!("cameras: {}", cameras.join(", "));
    match Pads::open() {
        Ok(pads) => println!("gamepads: {:?}", pads.names()),
        Err(e) => println!("gamepads: unavailable, {e}"),
    }
    Ok(())
}

fn print(report: &Report) {
    for s in &report.samples {
        let [x, y, z] = s.player;
        let [a, b, c] = s.eye;
        let top = s.bodies.iter().fold(0.0f32, |top, p| top.max(p[1]));
        println!(
            "{} step {} camera {:?} player {x:.2} {y:.2} {z:.2} eye {a:.2} {b:.2} {c:.2} bodies {} top {top:.2} score {} {}",
            report.demo,
            s.step,
            s.camera,
            s.bodies.len(),
            s.score,
            s.outcome
        );
    }
    if let Some(still) = &report.still {
        println!("still {}", still.display());
    }
}

fn execute(cli: Cli, log: LoggerHandle) -> Result<()> {
    match cli.command {
        Some(Command::Info) => info(),
        Some(Command::Run {
            demo,
            steps,
            every,
            script,
            size,
            out,
            level,
            json,
        }) => {
            let demo = Demo::from(demo);
            let script = Script::parse(&script).map_err(|e| anyhow!(e))?;
            let began = std::time::Instant::now();
            log::info!("run {} for {steps} steps", demo.key());
            let levels = levels(level.as_deref().map(|p| (demo, p)))?;
            let mut reports = Vec::new();
            for size in size {
                let mut r = headless::renderer()?;
                reports.push(headless::run(
                    &mut r,
                    Run {
                        demo,
                        levels: levels.clone(),
                        script: &script,
                        steps,
                        every,
                        size,
                        out: out.as_deref(),
                    },
                )?);
            }
            if json {
                println!("{}", serde_json::to_string(&reports)?);
            } else {
                reports.iter().for_each(print);
            }
            log::info!("run ended in {:.1} s", began.elapsed().as_secs_f32());
            match reports.iter().find_map(|r| r.problem.as_deref()) {
                Some(problem) => bail!("{problem}"),
                None => Ok(()),
            }
        }
        None => {
            let mut app = App::new(levels(None)?);
            if let Some(demo) = cli.demo {
                app.open(demo.into());
            }
            let window = Window {
                app,
                events: Vec::new(),
                pads: open_pads(),
                seen: Vec::new(),
                log,
                verbose: false,
            };
            let options = Options {
                title: "glasswork games".into(),
                size: Some((1280, 720)),
                software: cli.software,
                max_seconds: cli.seconds,
                ..Options::default()
            };
            winit_run::run(window, options)?;
            Ok(())
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let (log, _) = start_log(cli.log_dir.as_deref())?;
    execute(cli, log).inspect_err(|e| log::error!("{e:?}"))
}
