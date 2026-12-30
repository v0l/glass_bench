use crate::app::App;
use crate::script::Script;
use crate::world::Demo;
use anyhow::{Context, Result};
use glasswork::render::image_out::write_png;
use glasswork::{Gpu, Renderer};
use glasswork_game::level::Level;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const STEPS_PER_SECOND: u32 = 60;
const SETTLE: u32 = 3;

#[derive(Clone, Debug, Serialize)]
pub struct Sample {
    pub step: u32,
    pub camera: &'static str,
    pub player: [f32; 3],
    pub eye: [f32; 3],
    pub score: u32,
    pub outcome: String,
    pub bodies: Vec<[f32; 3]>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub demo: &'static str,
    pub size: [u32; 2],
    pub samples: Vec<Sample>,
    pub still: Option<PathBuf>,
    pub problem: Option<String>,
}

pub struct Run<'a> {
    pub demo: Demo,
    pub levels: [Level; 3],
    pub script: &'a Script,
    pub steps: u32,
    pub every: u32,
    pub size: [u32; 2],
    pub out: Option<&'a Path>,
}

fn sample(app: &App, step: u32) -> Option<Sample> {
    let world = app.world.as_ref()?;
    Some(Sample {
        step,
        camera: world.rig.name(),
        player: world.player().to_array(),
        eye: world.shot.eye.to_array(),
        score: world.rules.score,
        outcome: format!("{:?}", world.rules.outcome),
        bodies: world
            .cubes
            .iter()
            .map(|c| c.solid.body)
            .chain(world.balls.iter().copied())
            .filter_map(|b| world.physics.current(b))
            .map(|p| p.translation.to_array())
            .collect(),
    })
}

pub fn renderer() -> Result<Renderer> {
    let gpu = Gpu::headless().context("no GPU adapter")?;
    Renderer::new(Arc::new(gpu)).context("renderer")
}

pub fn run(r: &mut Renderer, run: Run) -> Result<Report> {
    let [w, h] = run.size;
    let (fw, fh) = (w as f32, h as f32);
    let dt = 1.0 / STEPS_PER_SECOND as f32;
    let mut app = App::new(run.levels);
    app.open(run.demo);
    for _ in 0..SETTLE {
        app.frame(r, &[], 0.0, fw, fh);
    }
    let mut samples = Vec::new();
    samples.extend(sample(&app, 0));
    let mut painted = app.frame(r, &[], 0.0, fw, fh);
    for step in 0..run.steps {
        let events = run.script.events(step, fw, fh);
        painted = app.frame(r, &events, dt, fw, fh);
        let done = step + 1;
        if done == run.steps || done % run.every.max(1) == 0 {
            samples.extend(sample(&app, done));
        }
    }
    let still = match run.out {
        Some(out) => {
            std::fs::create_dir_all(out)?;
            r.render(&painted)?;
            let (pw, ph, rgba) = r.read_rgba()?;
            let path = out.join(format!("{}-{pw}x{ph}.png", run.demo.key()));
            write_png(&path, pw, ph, &rgba)?;
            log::info!("still written to {}", path.display());
            Some(path)
        }
        None => None,
    };
    Ok(Report {
        demo: run.demo.key(),
        size: run.size,
        samples,
        still,
        problem: app.problem,
    })
}
