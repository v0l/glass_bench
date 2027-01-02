use anyhow::{Context, Result, anyhow, bail};
use clap::{Parser, Subcommand};
use flexi_logger::{
    Cleanup, Criterion, Duplicate, FileSpec, LogSpecification, Logger, LoggerHandle, Naming,
};
use glasswork::core::input::{Event, KeyName};
use glasswork::winit_run::{self, Options, WindowApp};
use glasswork::{Painter, Renderer};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use glasswork_game::gamepad::Pads;
use glasswork_game::store::Store;
use glasswork_games_demo::app::{App, TITLE, time_text};
use glasswork_games_demo::course::Course;
use glasswork_games_demo::headless::{self, Report, Run, STEPS_PER_SECOND};
use glasswork_games_demo::kit::Assets;
use glasswork_games_demo::script::Script;
use std::path::{Path, PathBuf};

const APP: &str = "glasswork-games-demo";
const LOG_BYTES: u64 = 1 << 20;
const LOG_FILES: usize = 3;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const PAD_WAIT_MS: u64 = 250;

#[derive(Parser)]
#[command(
    name = "games_demo",
    about = "Island Hop, a small platform game on glasswork",
    version
)]
struct Cli {
    #[arg(long, global = true, help = "Folder for the rotating log")]
    log_dir: Option<PathBuf>,
    #[arg(
        long,
        global = true,
        help = "Folder for saved progress, defaults to the data folder"
    )]
    save_dir: Option<PathBuf>,
    #[arg(
        long,
        global = true,
        help = "Folder or zip to load models and textures from, instead of the built in ones"
    )]
    assets: Option<PathBuf>,
    #[arg(long, help = "Draw with the software adapter")]
    software: bool,
    #[arg(long, help = "Close the window after this long")]
    seconds: Option<f32>,
    #[arg(long, help = "Open the window on this course, from 1")]
    course: Option<usize>,
    #[arg(long, help = "Let the game play itself")]
    bot: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Play without a window, from a script or by itself")]
    Run {
        #[arg(help = "Course number from 1, or nothing for the title screen")]
        course: Option<usize>,
        #[arg(long, default_value_t = 180)]
        steps: u32,
        #[arg(long, default_value_t = STEPS_PER_SECOND)]
        every: u32,
        #[arg(
            long,
            default_value = "",
            help = "STEP:VERB=VALUE words: down=w up=w press=space tap=x,y drag=x,y,x,y touch=id,start|move|end,x,y"
        )]
        script: String,
        #[arg(long, help = "Let the game play itself")]
        bot: bool,
        #[arg(long, value_parser = size, default_value = "1280x720")]
        size: Vec<[u32; 2]>,
        #[arg(long, help = "Write a still per size here")]
        out: Option<PathBuf>,
        #[arg(long, help = "Course file to play instead of the built in ones")]
        file: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Load every model and texture and print where each came from")]
    Assets {
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Print the courses and gamepads")]
    Info,
    #[command(about = "Log gamepad devices and events for a few seconds")]
    Pads {
        #[arg(long, default_value_t = 5)]
        seconds: u32,
    },
    #[command(about = "List a level's embedded models, formats and placements")]
    Check {
        #[arg(help = "Level TOML file to check")]
        file: PathBuf,
    },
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

fn start_log(dir: Option<&Path>) -> Result<LoggerHandle> {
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
    Ok(handle)
}

struct Window {
    app: App,
    events: Vec<Event>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pads: Option<Pads>,
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    seen: Vec<String>,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    mobile_pads: Option<Box<glasswork::mobile_pads::MobilePads>>,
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

    #[cfg(any(target_os = "android", target_os = "ios"))]
    fn set_pads(&mut self, pads: Option<Box<glasswork::mobile_pads::MobilePads>>) {
        self.mobile_pads = pads;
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
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some(pads) = &mut self.pads {
            let look = pads.poll(&mut self.app.controls, App::pad_slot());
            self.app.look_stick(look, dt);
            let names = pads.names();
            if names != self.seen {
                log::info!("gamepads: {names:?}");
                self.seen = names;
            }
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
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

    fn needs_redraw(&self) -> bool {
        self.app.animating()
    }

    fn wait_ms(&self) -> u64 {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if self.pads.is_some() {
            return PAD_WAIT_MS;
        }
        0
    }
}

fn open_store(dir: Option<&Path>) -> Result<Store> {
    let dir = match dir {
        Some(dir) => dir.to_path_buf(),
        None => Store::default_dir(APP).ok_or_else(|| anyhow!("no data folder on this system"))?,
    };
    Store::open(dir).map_err(|e| anyhow!("{e}"))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn open_pads() -> Option<Pads> {
    match Pads::open() {
        Ok(pads) => Some(pads),
        Err(e) => {
            log::warn!("no gamepad support: {e}");
            None
        }
    }
}

fn courses() -> Result<Vec<Course>> {
    Course::all().map_err(|e| anyhow!(e))
}

fn pick(course: usize, of: usize) -> Result<usize> {
    if (1..=of).contains(&course) {
        Ok(course - 1)
    } else {
        bail!("there is no course {course}, pick 1 to {of}")
    }
}

fn check(file: &Path) -> Result<()> {
    use glasswork_game::level::Level;
    match Course::load(file) {
        Ok(course) => {
            print!("{}", glasswork_game::level::describe(&course.models));
            return Ok(());
        }
        Err(course_error) => {
            let level = Level::load(file).map_err(|level_error| {
                anyhow!("not a course ({course_error}); not a level ({level_error})")
            })?;
            print!("{}", glasswork_game::level::describe(&level.models));
        }
    }
    Ok(())
}

fn info() -> Result<()> {
    for (i, course) in courses()?.iter().enumerate() {
        let (width, depth) = course.ground.size();
        println!(
            "course {}: {}, {width}x{depth} m, {} jewels, {} coins, beat {}",
            i + 1,
            course.name,
            course.places("jewel").len(),
            course.places("coin").len(),
            time_text(course.par)
        );
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    match Pads::open() {
        Ok(pads) => println!("gamepads: {:?}", pads.names()),
        Err(e) => println!("gamepads: unavailable, {e}"),
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    println!("gamepads: mobile pads are read by the window, use --log to see them");
    Ok(())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn pads_log(seconds: u32) -> Result<()> {
    let mut pads = match Pads::open() {
        Ok(pads) => pads,
        Err(e) => {
            println!("gamepads: unavailable, {e}");
            return Ok(());
        }
    };
    println!("gamepads: {:?}", pads.names());
    let mut players = vec![glasswork_game::controls::Controls::new(
        glasswork_games_demo::app::key_map(),
    )];
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds as u64);
    while std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(PAD_WAIT_MS));
        for line in pads.poll_players(&mut players, App::pad_slot()) {
            println!("{line}");
        }
    }
    println!("gamepads: {:?}", pads.names());
    Ok(())
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn pads_log(seconds: u32) -> Result<()> {
    println!(
        "gamepads: mobile pads need the window, play with the app and watch the log for {seconds} seconds"
    );
    Ok(())
}

fn print(report: &Report) {
    for s in &report.samples {
        let [x, y, z] = s.hero;
        println!(
            "{} step {} {} {} time {} hero {x:.2} {y:.2} {z:.2} hearts {} coins {} jewels {} stars {} anim {} steps {} landings {}",
            report.course,
            s.step,
            s.screen,
            s.outcome,
            time_text(s.seconds),
            s.hearts,
            s.coins,
            s.jewels,
            s.stars,
            s.animation.state,
            s.animation.footsteps,
            s.animation.landings
        );
    }
    if let Some(still) = &report.still {
        println!("still {}", still.display());
    }
    println!("sounds {}", report.sounds.join(", "));
    println!("music {}", report.music_started);
}

fn list_assets(from: Option<&Path>, json: bool) -> Result<()> {
    let began = std::time::Instant::now();
    let assets = Assets::open(from)?;
    let loaded = assets.list()?;
    if json {
        println!("{}", serde_json::to_string(&loaded)?);
    } else {
        for a in &loaded {
            println!("{} {}: {} (from {})", a.kind, a.id, a.detail, a.from);
        }
    }
    log::info!(
        "{} assets loaded from {} in {:?}",
        loaded.len(),
        assets.source(),
        began.elapsed()
    );
    Ok(())
}

fn execute(cli: Cli, log: LoggerHandle) -> Result<()> {
    match cli.command {
        Some(Command::Assets { json }) => list_assets(cli.assets.as_deref(), json),
        Some(Command::Info) => info(),
        Some(Command::Pads { seconds }) => pads_log(seconds),
        Some(Command::Check { file }) => check(&file),
        Some(Command::Run {
            course,
            steps,
            every,
            script,
            bot,
            size,
            out,
            file,
            json,
        }) => {
            let script = Script::parse(&script).map_err(|e| anyhow!(e))?;
            let (courses, open) = match file {
                Some(path) => (vec![Course::load(&path).map_err(|e| anyhow!(e))?], Some(0)),
                None => {
                    let courses = courses()?;
                    let open = course.map(|c| pick(c, courses.len())).transpose()?;
                    (courses, open)
                }
            };
            let began = std::time::Instant::now();
            log::info!("run {open:?} for {steps} steps, by itself: {bot}");
            let mut reports = Vec::new();
            for size in size {
                let mut r = headless::renderer()?;
                let run = Run {
                    courses: courses.clone(),
                    open,
                    script: &script,
                    bot,
                    steps,
                    every,
                    size,
                    out: out.as_deref(),
                    assets: cli.assets.as_deref(),
                };
                reports.push(headless::run(&mut r, run)?);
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
            let courses = courses()?;
            let open = cli.course.map(|c| pick(c, courses.len())).transpose()?;
            let store = open_store(cli.save_dir.as_deref())?;
            let mut app = App::with_store(courses, Some(store))?;
            app.use_assets(Assets::open(cli.assets.as_deref())?);
            if let Some(course) = open {
                app.open(course);
            }
            if cli.bot {
                app.play_by_itself();
            }
            let window = Window {
                app,
                events: Vec::new(),
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                pads: open_pads(),
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                seen: Vec::new(),
                #[cfg(any(target_os = "android", target_os = "ios"))]
                mobile_pads: None,
                log,
                verbose: false,
            };
            let options = Options {
                title: TITLE.into(),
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

#[cfg(not(target_os = "android"))]
fn main() -> Result<()> {
    run_cli()
}

#[cfg(not(target_os = "android"))]
fn run_cli() -> Result<()> {
    let cli = Cli::parse();
    let log = start_log(cli.log_dir.as_deref())?;
    execute(cli, log).inspect_err(|e| log::error!("{e:?}"))
}
