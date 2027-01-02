use crate::app::App;
use crate::course::Course;
use crate::kit::Assets;
use crate::script::Script;
use crate::view::HeroPlay;
use anyhow::{Context, Result};
use glasswork::render::image_out::write_png;
use glasswork::{Gpu, Renderer};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const STEPS_PER_SECOND: u32 = 60;
const SETTLE: u32 = 3;

#[derive(Clone, Debug, Serialize)]
pub struct Sample {
    pub step: u32,
    pub screen: String,
    pub outcome: String,
    pub seconds: f32,
    pub hero: [f32; 3],
    pub eye: [f32; 3],
    pub hearts: u32,
    pub coins: usize,
    pub jewels: usize,
    pub stars: usize,
    pub animation: HeroPlay,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub course: String,
    pub size: [u32; 2],
    pub samples: Vec<Sample>,
    pub sounds: Vec<String>,
    pub music_started: bool,
    pub still: Option<PathBuf>,
    pub problem: Option<String>,
}

pub struct Run<'a> {
    pub courses: Vec<Course>,
    pub open: Option<usize>,
    pub script: &'a Script,
    pub bot: bool,
    pub steps: u32,
    pub every: u32,
    pub size: [u32; 2],
    pub out: Option<&'a Path>,
    pub assets: Option<&'a Path>,
}

fn sample(app: &App, step: u32) -> Sample {
    let world = &app.world;
    Sample {
        step,
        screen: format!("{:?}", app.screen()),
        outcome: format!("{:?}", world.outcome),
        seconds: world.clock,
        hero: world.feet().to_array(),
        eye: world.shot.eye.to_array(),
        hearts: world.hearts,
        coins: world.coins_taken(),
        jewels: world.jewels_taken(),
        stars: world.stars().iter().filter(|s| **s).count(),
        animation: app.hero_play(),
    }
}

pub fn renderer() -> Result<Renderer> {
    let gpu = Gpu::headless().context("no GPU adapter")?;
    Renderer::new(Arc::new(gpu)).context("renderer")
}

pub fn run(r: &mut Renderer, run: Run) -> Result<Report> {
    let [w, h] = run.size;
    let (fw, fh) = (w as f32, h as f32);
    let dt = 1.0 / STEPS_PER_SECOND as f32;
    let mut app = App::new(run.courses)?;
    app.use_assets(Assets::open(run.assets)?);
    if let Some(course) = run.open {
        app.open(course);
    }
    if run.bot {
        app.play_by_itself();
    }
    let mut painted = app.frame(r, &[], 0.0, fw, fh);
    for _ in 0..SETTLE {
        painted = app.frame(r, &[], 0.0, fw, fh);
    }
    let mut samples = vec![sample(&app, 0)];
    for step in 0..run.steps {
        let events = run.script.events(step, fw, fh);
        painted = app.frame(r, &events, dt, fw, fh);
        let done = step + 1;
        if done == run.steps || done % run.every.max(1) == 0 {
            samples.push(sample(&app, done));
        }
    }
    let name = run
        .open
        .map_or("title".to_string(), |c| format!("course-{}", c + 1));
    let still = match run.out {
        Some(out) => {
            std::fs::create_dir_all(out)?;
            r.render(&painted)?;
            let (pw, ph, rgba) = r.read_rgba()?;
            let path = out.join(format!("{name}-{pw}x{ph}.png"));
            write_png(&path, pw, ph, &rgba)?;
            log::info!("still written to {}", path.display());
            Some(path)
        }
        None => None,
    };
    Ok(Report {
        course: name,
        size: run.size,
        samples,
        sounds: app.sounds.iter().map(|s| format!("{s:?}")).collect(),
        music_started: app.music_started,
        still,
        problem: app.problem,
    })
}
