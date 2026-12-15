use super::json::Json;
use super::stats::Dist;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub quads: usize,
    pub glyphs: usize,
    pub panels: usize,
    pub textures: usize,
}

impl Load {
    pub const GROWTH: f32 = 1.3;

    pub fn step(index: usize) -> Load {
        let k = Self::GROWTH.powi(index.saturating_sub(1) as i32);
        Load {
            quads: (200.0 * k).round() as usize,
            glyphs: (120.0 * k).round() as usize,
            panels: (2.0 * k).round() as usize,
            textures: (8.0 * k).round() as usize,
        }
    }

    pub fn to_json(&self) -> Json {
        Json::obj(vec![
            ("quads", Json::num(self.quads as f64)),
            ("glyphs", Json::num(self.glyphs as f64)),
            ("panels", Json::num(self.panels as f64)),
            ("textures", Json::num(self.textures as f64)),
        ])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepResult {
    pub index: usize,
    pub load: Load,
    pub p95: f32,
    pub p50: f32,
    pub frames: usize,
    pub met: bool,
}

#[derive(Clone, Debug)]
pub struct Ramp {
    interval_ms: f32,
    max_steps: usize,
    current: Vec<f32>,
    results: Vec<StepResult>,
    finished: bool,
}

impl Ramp {
    pub fn new(interval_ms: f32, max_steps: usize) -> Ramp {
        Ramp {
            interval_ms,
            max_steps: max_steps.max(1),
            current: Vec::new(),
            results: Vec::new(),
            finished: false,
        }
    }

    pub fn interval_ms(&self) -> f32 {
        self.interval_ms
    }

    pub fn step_index(&self) -> usize {
        self.results.len() + 1
    }

    pub fn load(&self) -> Load {
        Load::step(self.step_index())
    }

    pub fn push(&mut self, frame_ms: f32) {
        self.current.push(frame_ms);
    }

    pub fn frames_in_step(&self) -> usize {
        self.current.len()
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn end_step(&mut self) {
        if self.finished {
            return;
        }
        let d = Dist::of(&self.current, self.interval_ms);
        let met = d.n > 0 && d.p95 <= self.interval_ms;
        self.results.push(StepResult {
            index: self.results.len() + 1,
            load: Load::step(self.results.len() + 1),
            p95: d.p95,
            p50: d.p50,
            frames: d.n,
            met,
        });
        self.current.clear();
        if !met || self.results.len() >= self.max_steps {
            self.finished = true;
        }
    }

    pub fn results(&self) -> &[StepResult] {
        &self.results
    }

    pub fn first_miss(&self) -> Option<StepResult> {
        self.results.iter().find(|r| !r.met).copied()
    }

    pub fn sustained(&self) -> Option<StepResult> {
        self.results.iter().take_while(|r| r.met).last().copied()
    }

    pub fn to_json(&self, step_seconds: f64) -> Json {
        let step = |r: &StepResult| {
            let mut j = r.load.to_json();
            j.set("index", Json::num(r.index as f64));
            j.set("p95", Json::num(r.p95));
            j.set("p50", Json::num(r.p50));
            j.set("frames", Json::num(r.frames as f64));
            j.set("met", Json::Bool(r.met));
            j
        };
        Json::obj(vec![
            ("interval_ms", Json::num(self.interval_ms)),
            ("step_seconds", Json::num(step_seconds)),
            ("growth", Json::num(Load::GROWTH)),
            ("steps", Json::Arr(self.results.iter().map(step).collect())),
            (
                "sustained",
                self.sustained().as_ref().map(step).unwrap_or(Json::Null),
            ),
            (
                "first_miss",
                self.first_miss().as_ref().map(step).unwrap_or(Json::Null),
            ),
        ])
    }
}
