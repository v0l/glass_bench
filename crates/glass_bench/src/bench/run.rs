use std::io;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use glass_bench_render::governor::{Ladder, level_name};
use glass_bench_render::{Quality, Renderer};
use glass_bench_ui::Theme;

use super::cli::{Config, ScenarioKind};
use super::json::Json;
use super::ramp::Ramp;
use super::record::{FrameRecord, Recorder};
use super::stage::Stage;
use super::sys::SysReader;

pub const RAMP_STEP_SECONDS: f32 = 2.0;
pub const RAMP_STEP_MIN_FRAMES: usize = 20;
pub const RAMP_MAX_STEPS: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Main,
    Ramp,
    Soak,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Main => "main",
            Phase::Ramp => "ramp",
            Phase::Soak => "soak",
        }
    }
}

pub struct Session {
    cfg: Config,
    stage: Stage,
    rec: Option<Recorder>,
    ladder: Ladder,
    ramp: Ramp,
    phase: Phase,
    started: Instant,
    step_started: f32,
    soak_started: f32,
    cycle_level: Option<usize>,
    built: Instant,
    build_ms: f32,
    quads_glyphs: (usize, usize),
    level: Quality,
    interval_ms: f32,
    index: u64,
    finished: bool,
    stem: String,
}

pub fn unix_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Session {
    pub fn new(cfg: Config, adapter: &str, w: u32, h: u32) -> Session {
        let interval_ms = 1000.0 / cfg.hz;
        let mut ladder = Ladder::new(cfg.quality.unwrap_or(Quality::High));
        ladder.set_refresh_hz(cfg.hz);
        let pinned =
            cfg.quality.is_some() || cfg.cycle_quality || cfg.scenario == ScenarioKind::Ramp;
        ladder.pinned = pinned;
        let level = ladder.level;
        let stem = format!("bench-{}-{}", cfg.scenario.name(), unix_time());
        let quality_label = match (cfg.cycle_quality, cfg.quality) {
            (true, _) => "all".to_string(),
            (_, Some(q)) => level_name(q).to_lowercase(),
            _ if pinned => "high".to_string(),
            _ => "auto".to_string(),
        };
        let meta = Json::obj(vec![
            ("scenario", Json::Str(cfg.scenario.name().into())),
            ("adapter", Json::Str(adapter.into())),
            ("headless", Json::Bool(cfg.headless)),
            ("width", Json::num(w)),
            ("height", Json::num(h)),
            ("hz", Json::num(cfg.hz)),
            ("interval_ms", Json::num(interval_ms)),
            ("quality", Json::Str(quality_label)),
            ("started_unix", Json::num(unix_time() as f64)),
        ]);
        let rec = Recorder::new(&cfg.out, &stem, meta, interval_ms, SysReader::host());
        let phase = if cfg.scenario == ScenarioKind::Ramp {
            Phase::Ramp
        } else {
            Phase::Main
        };
        Session {
            stage: Stage::new(cfg.scenario, Theme::cinema(), w, h, cfg.hz),
            rec: Some(rec),
            ladder,
            ramp: Ramp::new(interval_ms, RAMP_MAX_STEPS),
            phase,
            started: Instant::now(),
            step_started: 0.0,
            soak_started: 0.0,
            cycle_level: None,
            built: Instant::now(),
            build_ms: 0.0,
            quads_glyphs: (0, 0),
            level,
            interval_ms,
            index: 0,
            finished: false,
            stem,
            cfg,
        }
    }

    pub fn interval_ms(&self) -> f32 {
        self.interval_ms
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn wall(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    pub fn frames(&self) -> u64 {
        self.index
    }

    fn quality_now(&mut self) -> Quality {
        if self.cfg.cycle_quality {
            let i = next_cycle_level(self.cycle_level, self.wall(), self.cfg.seconds);
            self.cycle_level = Some(i);
            Quality::ALL[i]
        } else {
            self.ladder.level
        }
    }

    pub fn begin(&mut self, r: &mut Renderer) -> glass_bench_render::Painter {
        self.built = Instant::now();
        self.level = self.quality_now();
        r.quality = self.level;
        if self.cfg.scenario == ScenarioKind::Ramp {
            let load = match self.phase {
                Phase::Soak => self.ramp.sustained().map(|s| s.load),
                _ => Some(self.ramp.load()),
            };
            if let Some(l) = load {
                self.stage.load = l;
            }
        }
        self.stage.step();
        if self.cfg.scenario == ScenarioKind::Demo {
            let wall = self.wall();
            self.stage.clock = wall;
            self.stage.scene = super::demo::scene_at(wall, self.cfg.seconds);
        }
        let p = self.stage.paint(r);
        self.build_ms = self.built.elapsed().as_secs_f32() * 1000.0;
        let glyphs: usize = p.text_runs().iter().map(|t| t.chars().count()).sum();
        self.quads_glyphs = (p.item_count(), glyphs);
        p
    }

    pub fn end(
        &mut self,
        r: &mut Renderer,
        encode_ms: f32,
        present_ms: f32,
        total_ms: f32,
    ) -> io::Result<()> {
        let t = self.wall();
        self.index += 1;
        let frame = FrameRecord {
            index: self.index,
            t,
            build_ms: self.build_ms,
            encode_ms,
            present_ms,
            total_ms,
            quads: r.stats.quads,
            glyphs: self.quads_glyphs.1,
            draws: r.stats.draws,
            blur_passes: r.stats.blur_passes,
            quality: level_name(self.level),
            phase: self.phase.name(),
            scene: if self.cfg.scenario == ScenarioKind::Demo {
                super::demo::SCENES[self.stage.scene]
            } else {
                ""
            },
            step: if self.phase == Phase::Ramp {
                self.ramp.step_index()
            } else {
                0
            },
            upload_bytes: self.stage.pool.take_uploaded(),
            tex_bytes: r.texture_bytes() as u64,
            tex_count: r.texture_count(),
        };
        if let Some(rec) = self.rec.as_mut() {
            rec.push(frame)?;
        }
        if !self.ladder.pinned {
            self.ladder.frame(t as f64, total_ms);
        }
        match self.phase {
            Phase::Main => {
                let cycled = !self.cfg.cycle_quality || self.cycle_level == Some(2);
                self.finished = t >= self.cfg.seconds && cycled;
            }
            Phase::Ramp => {
                self.ramp.push(total_ms);
                let due = t - self.step_started >= RAMP_STEP_SECONDS
                    && self.ramp.frames_in_step() >= RAMP_STEP_MIN_FRAMES;
                if due {
                    self.ramp.end_step();
                    self.step_started = t;
                    if self.ramp.is_finished() {
                        if self.cfg.soak_minutes > 0.0 && self.ramp.sustained().is_some() {
                            self.phase = Phase::Soak;
                            self.soak_started = t;
                        } else {
                            self.finished = true;
                        }
                    }
                }
            }
            Phase::Soak => {
                self.finished = t - self.soak_started >= self.cfg.soak_minutes * 60.0;
            }
        }
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<(PathBuf, PathBuf)> {
        let rec = self.rec.take().expect("recorder");
        let mut extra = Vec::new();
        if self.cfg.scenario == ScenarioKind::Ramp {
            extra.push(("ramp", self.ramp.to_json(RAMP_STEP_SECONDS as f64)));
        }
        extra.push((
            "stats",
            Json::obj(vec![
                ("keys", Json::num(self.stage.issued.keys as f64)),
                ("scrolls", Json::num(self.stage.issued.scrolls as f64)),
                ("flings", Json::num(self.stage.issued.flings as f64)),
                ("drags", Json::num(self.stage.issued.drags as f64)),
                ("stem", Json::Str(self.stem.clone())),
            ]),
        ));
        rec.finish(extra)
    }
}

pub fn next_cycle_level(previous: Option<usize>, wall: f32, seconds: f32) -> usize {
    let third = (seconds / 3.0).max(0.001);
    let target = ((wall / third) as usize).min(2);
    match previous {
        None => 0,
        Some(p) => target.min(p + 1).max(p),
    }
}

pub fn run_headless(cfg: Config, renderer: &mut Renderer) -> Result<(PathBuf, PathBuf)> {
    let adapter = renderer.gpu.adapter_name();
    let (w, h) = (cfg.width, cfg.height);
    let mut s = Session::new(cfg, &adapter, w, h);
    while !s.is_finished() {
        let p = s.begin(renderer);
        let t0 = Instant::now();
        renderer.render(&p)?;
        let encode_ms = renderer
            .stats
            .cpu_ms
            .max(t0.elapsed().as_secs_f32() * 1000.0);
        let t1 = Instant::now();
        renderer.wait_idle();
        let present_ms = t1.elapsed().as_secs_f32() * 1000.0;
        let total = s.build_ms + encode_ms + present_ms;
        s.end(renderer, encode_ms, present_ms, total)?;
    }
    Ok(s.finish()?)
}

#[cfg(test)]
mod cycle_tests {
    use super::next_cycle_level;

    fn visited(frame_seconds: f32, seconds: f32) -> Vec<usize> {
        let mut seen = Vec::new();
        let mut level = None;
        let mut wall = 0.0;
        loop {
            let i = next_cycle_level(level, wall, seconds);
            level = Some(i);
            if seen.last() != Some(&i) {
                seen.push(i);
            }
            wall += frame_seconds;
            if wall >= seconds && i == 2 {
                return seen;
            }
        }
    }

    #[test]
    fn cycling_visits_every_level_for_any_frame_duration() {
        for frame in [0.001, 0.016, 0.2, 0.5, 0.9, 1.0, 5.0] {
            assert_eq!(visited(frame, 1.0), vec![0, 1, 2], "frame {frame}");
        }
    }
}
